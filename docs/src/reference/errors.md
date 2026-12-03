# Errors

[Branch on the exit status](../automation/scripts.md#branch-on-the-exit-status)
gives the exit status of an error. Without `--json`, standard error gets one
error line. [The look of each line](./formats.md#the-look-of-each-line) gives
its look:

```text
{{#include ../output/auto-error-text.txt}}
```

With `--json --quiet`, standard error gets one JSON line. Use `--quiet`, or
`STRATA_QUIET`, so that no progress note shares the stream:

```text
{{#include ../output/auto-error.txt}}
```

`snapshot` of one object takes `--json` too, also with `-o`. A record is always
JSON, so `--json` changes only the error. Here two registries have the pack
version:

```text
{{#include ../output/pack-ambiguous-json.txt}}
```

`kind` is a stable name. A new release can add a kind. A kind keeps its meaning.
`message` is the sentence that the terminal shows. The other fields belong to
the kind.

| Kind | Cause | Fields |
| --- | --- | --- |
| `missing-credential` | No API key. | `variable`, `alternate` |
| `api` | Palette answered with an error status. The message gives the code and the message of Palette, not the JSON of the body. `body` holds the body as Palette sent it, with no copy of the API key: strata writes `********` over it. On a 401 or a 403, the message names the key. A 403 with the code `ProjectUidIsNotEmpty` names the tenant scope in its place: the route takes no project. A denial names what Palette denied, such as a permission: see [Refusals that strata does not send again](#refusals-that-strata-does-not-send-again). | `method`, `path`, `status`, `body` |
| `retry-after-too-long` | Palette asked for a longer wait than `STRATA_MAX_RETRY_AFTER`. | `method`, `path`, `status`, `retryAfter`, `limit` |
| `invalid-setting` | A variable has a value that strata cannot read. | `variable`, `value` |
| `pattern` | A record pattern is not valid, or matches no file. | `pattern` |
| `transport` | The request did not reach Palette, or the answer did not arrive whole. | `method`, `path` |
| `not-json` | Palette answered with a body that is not JSON. | `method`, `path` |
| `not-archive` | Palette answered the download of a profile version with a file that strata cannot read. The file is no gzip or no tar, or its list of the packs does not parse. A file of one pack that is no archive, or that the download does not hold, does not give this error: see `archivesNotReadable` of [`strata-chain/1`](./documents.md#strata-chain1). See [The download of a version](../internals/palette/profiles.md#the-download-of-a-version). | `method`, `path` |
| `profile-not-found` | No profile version with this name and version in the scope. | `name`, `version`, `tenantScope` |
| `profile-name-ambiguous` | Two or more profile versions in the scope have this name and version: a profile of the tenant and a profile of the project. Give the uid in place of the name. | `name`, `version`, `profiles[]` of `uid` and `scope` |
| `no-draft` | A `<ref>@draft` named a profile version with no draft: Palette holds only its published template. | `name`, `version`, `uid` |
| `cluster-profile-not-found` | The cluster runs no profile with this name or uid. | `cluster`, `profile`, `applied` |
| `profile-ref-required` | The command needs a profile, and got a cluster, an edge host, a cluster group, an app profile, a pack, or a record of one. | `reference` |
| `record-not-a-source` | `snapshot` got a record. It writes one, and does not read one. | `path` |
| `palette-refuses` | `snapshot --validate` asked Palette whether it takes the version, and Palette refused its name, its version, or its packs. Strata prints each error as a `palette    refuses:` line first, and writes no record. With `--json`, strata prints no such line: `errors` holds each error. | `reference`, `errors[]` of `pack`, `code`, and `message` |
| `usage` | The command line cannot work as given. See [The usage errors](#the-usage-errors). | |
| `stale-record` | The record of the update that waits for a cluster holds a profile that the cluster does not run now. The record is older than the cluster. See [The refusals that a record or a cluster causes](#the-refusals-that-a-record-or-a-cluster-causes). | `cluster`, `name`, `profile` |
| `cluster-template-governs` | A cluster template governs the cluster, and `compare --repave` asks about a change that gives pack values to a profile that the cluster runs. The route of the template takes no pack values. | `cluster`, `template` |
| `no-cloud-config` | The document of the cluster names no cloud config, so `snapshot --shape` has nothing to read. | `cluster` |
| `candidate-invalid` | The candidate file has a problem, or it gives a value that Palette changes at the create. A rule that only the create of Palette checks also gives this kind. Then the message names the code of Palette, and `code` holds it. For the rules of the validate route, `snapshot --validate` asks Palette. See [Checks before any request](candidate-file.md#checks-before-any-request). | `path`, `code` for a rule of the create |
| `pack-not-found` | The registry has no such pack version or tag. `unsynced` names the registries that Palette does not sync, among the ones that strata asked. Palette lists a pack of such a registry only while a profile pins the pack. | `name`, `version`, `registry`, `tag` when given, `unsynced` when it is not empty |
| `pack-name-not-found` | No visible registry offers a pack of that name. `unsynced` names the visible registries that Palette does not sync. | `name`, `unsynced` when it is not empty |
| `pack-unavailable` | Spectro Cloud retired the version: its `system_state` in the listing is `disabled` or `deleted`. Palette does not serve it, and refuses a profile that pins it. A version with the mark `disabled` is not this error: Palette serves it, and `--validate` asks Palette. | `name`, `version`, `registry`, `state` |
| `registry-not-found` | No visible registry has this name. | `registry`, `available` |
| `registry-name-ambiguous` | Two or more visible registries have this name: a registry of the system and a registry of the tenant. Give the uid in place of the name. | `name`, `uids` |
| `pack-in-several-registries` | A `pack:` ref named no registry, and more than one has the version. The message names `strata list --pack <name>`, which gives the registry of the pack in each profile version, as a ref takes it. `registries` gives each registry as a ref takes it: by its name, or by its uid when the name holds a `/`. | `name`, `version`, `registries` |
| `project-not-found` | No visible project has this name. A ref `project:<project>/<ref>` also gives it for a uid that no visible project has. The message names a text with the form of a uid as a uid, and each other text as a name. `name` holds the text. See [Refs](./refs.md). | `name`, `available` |
| `project-denied` | Palette refused the key in the project of a ref `project:<project>/<ref>` with a [denial](#refusals-that-strata-does-not-send-again), such as `ResourceAccessDenied`. Strata reads each project with one key, so the message names the project. `error` holds the answer of Palette as an error of the kind `api`. See [Refs](./refs.md). | `project`, `error` |
| `cluster-not-found` | No cluster in the scope has this name. | `cluster`, `available` |
| `cluster-name-ambiguous` | Two or more clusters in the scope have this name. | `name`, `uids` |
| `edge-host-not-found` | No edge host in the scope has this uid or name. | `edgeHost`, `available` |
| `edge-host-name-ambiguous` | Two or more edge hosts in the scope have this name. | `name`, `uids` |
| `cluster-group-not-found` | No cluster group in the scope has this uid or name. | `clusterGroup`, `available` |
| `cluster-group-name-ambiguous` | Two or more cluster groups in the scope have this name. | `name`, `uids` |
| `filter-not-found` | No saved tag filter of the tenant has this name or uid. | `filter`, `available` |
| `filter-name-ambiguous` | Two or more saved tag filters have this name. | `name`, `uids` |
| `app-profile-not-found` | No app profile in the scope has this name and version. | `name`, `version`, `available` |
| `app-profile-name-ambiguous` | Two or more app profiles in the scope have this name and version. Palette refuses a second one only in one scope. Give the uid in place of the name. | `name`, `version`, `uids` |
| `not-snapshot` | The file is not a strata snapshot. | `path` |
| `unsupported-schema` | The file is a record, or a report for `behind --since`, of a schema id that this strata does not read. | `path`, `found`, `supported` |
| `snapshot-schema` | The record, or the report for `behind --since`, does not match its schema. The message names the field that does not match, such as `variables[0].name` or `source.cluster.profiles[0].version`, and says to take the file again. | `path`, `schema`, `field` unless the document as a whole does not match |
| `log-invalid` | `strata report` read a line of the log of the unknown values that is not a line of `strata-unknown/1`. The line has a field outside the list, a missing field, or a field of the wrong type. Or a field holds a text that the document does not allow, such as the path of a real request. The message gives the number of the line. Strata prints nothing and marks nothing. See [What strata never reports](./report.md#what-strata-never-reports). | `path`, `line` |
| `report-send` | The endpoint did not take the report. Strata could not reach it, the endpoint answered a status outside 2xx, or the report was not valid. A run never fails with this error. It prints the message as a warning, and `--quiet` hides it. The next send holds the lines again. See [Send the report by itself](./report.md#send-the-report-by-itself). | `endpoint` |
| `no-uid` | The record has no uid, for example a candidate record. | |
| `io` | Strata cannot read or write the file. | `path` |
| `empty-file` | A file in a `--from-raw` directory is empty. | `path` |
| `file-not-json` | A file in a `--from-raw` directory is not JSON. | `path` |
| `serialize` | Strata could not write a document. A mask of a secret also gives it: strata cannot read the values, or cannot write them again. See [Values that the parser cannot read](../internals/hashes.md#values-that-the-parser-cannot-read). The values can also hold the tag of binary data: see [The tag of binary data](../internals/palette/profiles.md#the-tag-of-binary-data). | |

The `message` of `api` gives the code and the message of Palette. `body`
holds the body as Palette sent it. Here the role of the key does not give
`filter.list`:

```text
{{#include ../output/list-denied-filters-json.txt}}
```

A record that is empty or is not JSON is `not-snapshot`.

The error `snapshot-schema` names the field that does not match. Here a person
edited a record, and the version of a profile in the cluster is `null`:

```text
{{#include ../output/tiers-edited-verify.txt}}
```

## The usage errors

A `usage` error comes before any request in these cases:

- `snapshot` with no ref and no `--from-raw`.
- `snapshot --raw-dir` of a ref that is not a profile or a cluster.
- `snapshot --validate` with `--from-raw`, a cluster ref, or an `@draft` ref.
- `behind --since` with a file that is not a `strata-behind/1` document.
- `behind --pin` with a key that no record pins from a registry.
- `compare --repave` or `compare --validate` with a pair that the refs show to
  be wrong. One side is an edge host, a cluster group, or a set of clusters.
  Or the pair is not a cluster and a profile version. `compare --repave` also
  takes `cluster:<c>` and `cluster:<c>@pending`.
- `verify` of a record of an object that a later release wrote. The record
  shows its kind, so `verify` needs no key.
- `strata-preflight --release` with a text that is not a version, such as
  `4.11.x`. Each rule with `releases` applies to such a release.

A record file shows its side when strata reads the file. That read is no
request, so these errors come before any request too.

Two `usage` errors can come after a request:

- `compare --repave cluster:<a> cluster:<b>@pending` gives one when `a` and `b`
  name two clusters. A name and a uid can name one cluster, so only the reads
  show that they name two.
- A ref with no version, such as `aws-stack`, gives one when it is the name of
  a profile. Strata reads such a ref as a uid, and Palette answers HTTP `404`.
  The listing of the scope then shows the name. The message lists each version
  of the name, and names `<name>@latest`. See
  [A name with no version](./refs.md#a-name-with-no-version).

## The refusals that a record or a cluster causes

The command is correct in these cases, but a record or a cluster stops it.
Each case has a kind of its own, and not `usage`. Each comes after the first
request, because only the document of the cluster shows it:

- `stale-record`: the record of the update that waits for a cluster holds a
  profile that the cluster does not run now. Record the update again with
  `cluster:<c>@pending`.
- `cluster-template-governs`: a cluster template governs the cluster, and
  `compare --repave` asks about a change that gives pack values to a profile
  that the cluster runs. The route of the template takes no pack values. See
  [A cluster in a cluster template](../commands/compare/repave.md#a-cluster-in-a-cluster-template).
- `no-cloud-config`: `snapshot --shape` reads the cloud config of a cluster,
  and the document of the cluster names none.

In each of the three, `cluster` is the uid of the cluster. `stale-record` adds
`name`, the name of the cluster, which its message shows. `no-cloud-config`
holds the name in `cluster` only when the document of the cluster gives no uid.

With `--json`, the fields of the kind are in the error. This is `stale-record`:

```text
{{#include ../output/edited-stale-record-json.txt}}
```

## Refusals that strata does not send again

Strata sends a request again after HTTP 5xx (see
[Settings](./settings.md)). Palette also answers some refusals with HTTP `500`.
If the request does not change, the refusal does not change. A second request
gets the same refusal. When the body of a 5xx has one of these codes in `code`, strata does
not send the request again. The error is `api`, with the status that Palette
sent.

| Code | Palette refuses |
| --- | --- |
| `DeletionResourceInUseError` | The delete of an object that another object uses. |
| `ResOperationForbidden` | An operation on this object, for this key. |
| `OperationForbidden` | An operation, for this key. |
| `ResourceAccessDenied` | A request in a project where no role of the key gives the access. |
| `NoRolesAssociated` | A request of a user with no role. |
| `ClusterProfileCreationValidationFailure` | A new profile that is not valid. |
| `ClusterProfileUpdateValidationFailure` | A change to a profile that is not valid. |
| `ClusterProfileInvalidPackState` | A profile that pins a pack version that is disabled or deleted. |
| `InvalidLimit` | A listing with a `limit` above the maximum. |
| `AwsKeyPairNotFound` | A key pair that the region does not hold, on the property route of AWS. |
| `FeatureNotSupported` | A feature that the cloud account does not support, such as a Pod Identity account on the property route of AWS. |

`OperationForbidden`, `ResourceAccessDenied`, and `NoRolesAssociated` are
denials: the key is right, and its roles do not give the access. `AccessDenied`
is the fourth denial. Palette gives it with HTTP `403` for a route as a whole,
so strata does not send it again either. The message of a denial ends with what
Palette denied:

| Code | The end of the message |
| --- | --- |
| `AccessDenied`, `OperationForbidden` | `the role of the key does not give the permission '<name>'`, with the permission that the message of Palette names |
| `ResourceAccessDenied` | `no role of the key in the project gives the access of the request` |
| `NoRolesAssociated` | `the user of the key has no role` |

A `403` that is a denial names the key too, unless an earlier answer to the
same key proved the key. A lookup of `PALETTE_PROJECT` is such an answer. A
client with another key starts with no proof, also at the same address in the
same process. See
[A kind that the key cannot read](../commands/list.md#a-kind-that-the-key-cannot-read).

`POST /v1/spectroclusters/{uid}/validate/packs` refuses the whole request with
HTTP `500` and one of these codes. Strata does not send it again.
`compare --validate` prints the refusal as the answer of Palette, with exit
`0` or `1` from the comparison. See
[Ask Palette if it accepts the packs](../commands/compare/validate.md).

| Code | Palette refuses |
| --- | --- |
| `PackValuesYamlInvalid` | Pack values that are not YAML. |
| `PackManifestYamlInvalid` | A manifest of a pack that is not YAML. |
| `ClusterDashboardPacksMutuallyExclusive` | Two dashboard packs that exclude each other. |
| `InvalidName` | A pack or a manifest with a name that is not valid. |
| `DuplicatePacksForbidden` | One pack two times in a profile. |
| `DuplicatePackManifestsForbidden` | One manifest two times in a pack. |
| `DuplicateClusterPacksForbidden` | One pack in two profiles of the cluster. |
| `MultiPackVersionsForbidden` | Two versions of one pack across the profiles. |
| `PackSpectroIntegrationNotSupported` | An integration pack that the cloud, or an imported cluster, does not support. |
| `ClusterProfileOidcNotConfigured` | An integration pack that needs an OIDC identity provider, when neither the Kubernetes pack nor the organization gives one. |
| `DisabledPacksForbidden` | A pack that is disabled. |

The same route refuses one more case with HTTP `403`, and not `500`. The code is
`PackValuesOverrideForbidden`, for a pack that an integration pack names as a
read-only dependency, with values other than its defaults. `compare --validate`
prints it as the answer of Palette too. Each other `403` is an error of strata.

`POST /v1/clusterprofiles/validate/packs` and
`POST /v1/clusterprofiles/{uid}/validate/packs` refuse the whole request with
HTTP `500` and one of these codes. Strata does not send it again.
`snapshot --validate` prints the refusal as the answer of Palette, with exit
`2` and the error `palette-refuses`. See
[Ask Palette before you publish](../commands/candidate.md#ask-palette-before-you-publish).

| Code | Palette refuses |
| --- | --- |
| `ClusterDashboardPacksMutuallyExclusive` | Two dashboard packs that exclude each other. |
| `PackValuesYamlInvalid` | Pack values that are not YAML. |
| `PackManifestYamlInvalid` | A manifest of a pack that is not YAML. |
| `DisabledPacksForbidden` | A pack that is disabled. |
| `SubResourceLimitValidationFailure` | More than 200 packs, or more than 200 manifests. |
| `ClusterProfilePacksInConflict` | For the route of an update: a pack name that is also in another profile of a cluster that runs the version. |

The API schema of both routes refuses two equal packs with HTTP `422`, and the
code is the number `610`. `snapshot --validate` prints it as the answer of
Palette too.

`behind` reads the refusals of the cluster route and of the route of an update as
the answer too. It prints them under `bump to`, and its exit does not change.
Each other error of a request is a `palette gave no answer` line there, and the
pin stays behind. See
[Palette accepts the move, or refuses it](../commands/behind.md#palette-accepts-the-move-or-refuses-it).

For a candidate, `snapshot --validate` also asks
`GET /v1/clusterprofiles/validate/name`. It refuses a name and a version that
the project holds with HTTP `409` and `ClusterProfileAlreadyExists`. It refuses
the name or the version with HTTP `500` and one of these codes:

| Code | Palette refuses |
| --- | --- |
| `ResourceNameEmpty` | An empty name. |
| `VersionParseFailure` | A version that does not parse as semver. |

It also asks `POST /v1/clusterprofiles/import/validate`. It refuses the whole
request with HTTP `409` and `ClusterProfileAlreadyExists`, or with HTTP `404`
and `PackMacroUndefined`, a macro that Palette does not define. It refuses a
body that the API schema does not take with HTTP `422`. It refuses the whole
request with HTTP `500` and one of these codes:

| Code | Palette refuses |
| --- | --- |
| `ResourceLimitValidationFailure` | A new profile in a tenant that holds the most profiles that its limit takes. |
| `SubResourceLimitValidationFailure` | More than 200 packs, or more than 200 manifests. |
| `UnSupportedCloudType` | A cloud type that Palette does not support. |
| `ClusterDashboardPacksMutuallyExclusive` | Two dashboard packs that exclude each other. |
| `InvalidName` | A manifest, or a manifest pack, with a name that is not a DNS-1123 label of 32 characters at most. |
| `DuplicatePacksForbidden` | One pack name two times in a profile. |
| `DuplicatePackManifestsForbidden` | One manifest name two times in a pack. |
| `MultiPackVersionsForbidden` | Two versions of one pack. |
| `PackValuesYamlInvalid` | Pack values that are not YAML. |
| `PackManifestYamlInvalid` | A manifest of a pack that is not YAML. |
| `PackSpectroIntegrationNotSupported` | An integration pack that the cloud does not support. |
| `ClusterProfileOidcNotConfigured` | An integration pack that needs an OIDC identity provider that no pack or organization gives. |
| `DisabledPacksForbidden` | A pack that is disabled. |
| `ResourceNameEmpty` | An empty name. |
| `VersionParseFailure` | A version that does not parse as semver. |
| `ClusterProfileCreationValidationFailure` | The variables, or the values and the dependencies of a pack. |

When the import validate route finds no registry that holds a pack of the body,
it checks nothing. It gives HTTP `500` with one of these codes. Strata does not
send it again, and the error is `api`, because Palette gave no answer about the
candidate: `ClusterProfileImportRegistriesNotFound`,
`ClusterProfileImportOciRegistriesNotFound`,
`ClusterProfileImportPrivateHelmRegistriesNotFound`, and
`ClusterProfileImportPackNotFound`.

Strata does not copy these checks. A candidate that breaks one of them gives a
record without `--validate`, and this refusal with `--validate`.

`strata preflight` asks `POST /v1/spectroclusters/{cloudType}/validate`. Strata
does not send its refusal again, and `palette-validate` reports it. See
[The validate routes](../internals/palette/validate-routes.md#post-v1spectroclusterscloudtypevalidate).

| Code | Palette refuses |
| --- | --- |
| `ControlPlanePoolRequired` | For AWS, Azure, MAAS, vSphere, and Edge: no pool of the control plane. |
| `AwsWorkerPoolAzsValidate` | For AWS: a worker pool with a zone that the control plane does not have. |
| `AwsDynamicWorkerPoolAzsRequired` | For AWS with no VPC: a worker pool with no zone. |
| `RequiredParam` | For AWS with a VPC, a machine pool with no subnet. |
| `InvalidName` | A name of the cluster, of a machine pool, of a manifest pack, or of a manifest that is not valid. |
| `DuplicatePacksForbidden` | One pack two times in a profile. |
| `DuplicatePackManifestsForbidden` | One manifest two times in a pack. |
| `MultiPackVersionsForbidden` | Two versions of one pack across the profiles. |
| `ClusterProfileDeleted` | A profile that is deleted. |
| `ClusterProfileIsNotValid` | A profile with a pack tag that the registry deleted. |
| `ClusterProfileIsNotPublished` | A profile that is a draft. |
| `MissingClusterInfraProfile` | A body with no infrastructure profile. |
| `ClusterProfilesNotSupported` | A profile of another cloud type than the route, and not of the cloud type `all`. |
| `ClusterDashboardPacksMutuallyExclusive` | Two dashboard packs that exclude each other. |
| `DuplicateClusterPacksForbidden` | One pack in two profiles of one workload scope. |
| `PackValuesYamlInvalid` | Pack values that are not YAML. |
| `PackManifestYamlInvalid` | A manifest of a pack that is not YAML. |
| `InvalidPackVariable` | A macro of a variable with no name in the values of a pack. |
| `PackSpectroIntegrationNotSupported` | An integration pack that the cloud does not support. |
| `ClusterProfileOidcNotConfigured` | An integration pack that needs an OIDC identity provider that no pack or organization gives. |
| `DisabledPacksForbidden` | A pack that is disabled. |
| `SubResourceLimitValidationFailure` | More packs, or more manifests, across the profiles than the limit of a cluster. |
| `PackForbidden` | When Palette runs in FIPS mode, a pack that is not FIPS compliant. |
| `InvalidDropDownVariable` | A value of a dropdown variable that is not the label of an option. |
| `InvalidVariable` | A value that the format or the pattern of its variable refuses, or no value for a required variable. |
| `ClusterVariablesNotFound` | Variables for a profile that has no variables. |
| `ClusterVariableCreateFailure` | A value of an immutable or hidden variable that is not its default value. |
| `NoRegionSpecified` | An empty region. |
| `InstanceTypeNotFound` | An instance type that Palette does not list for the region. |
| `CustomInstanceTypeNotFound` | For GCP and GKE: an instance type that Palette does not list, and that no custom type of the region matches. |
| `ReservedTags` | For Azure: a label key `microsoft`, `azure`, or `windows`. |
| `GcpTagValidationFailure` | For GCP: a label key that GCP refuses. |
| `SshKeyValidationFailure` | For vSphere and Edge: an SSH key that is not a public key. |
| `K8SCidrOverlap` | For AWS with a VPC, a pod CIDR or a service CIDR of the Kubernetes pack that overlaps the CIDR of the VPC. |
| `CidrParseError` | For AWS with a VPC, a pod CIDR or a service CIDR of the Kubernetes pack that is not a CIDR. |

The route refuses four more faults of the body with HTTP `403`, and not `500`. It
also refuses a create in a tenant at three of its limits with HTTP `403`.
`palette-validate` reads each one as the answer of the route too:

| Code | Palette refuses |
| --- | --- |
| `MultipleSystemProfilesNotSupported` | Two system profiles. |
| `ClusterOperationNotAllowedInvalidPackState` | A pack in the state `deleted`. |
| `PackValuesOverrideForbidden` | A pack that an integration pack names as a read-only dependency, with values other than its defaults. |
| `ClusterFipsNotSupported` | When Palette runs in FIPS mode, a cloud that does not support FIPS. |
| `FreemiumLimitExceeded` | A create in a trial tenant over its usage. |
| `FreemiumActiveClusterLimitExceeded` | A create in a trial tenant over its limit of active clusters. |
| `MarketplaceUsageLimitExceeded` | A create in a tenant of the AWS Marketplace over its usage. |

Each other `403` of the route, such as `AccessDenied` for the role of the key,
is an error of the check. A refusal of the body with HTTP `400`, `404`, or `409`
is an answer of the route.

A live run shows `ClusterProfilesNotSupported`, `RequiredParam`, and
`K8SCidrOverlap`. The code of Palette shows the other codes, and no live run
shows them yet.

A 5xx with a different code, or with no code, is a fault. Strata sends the
request again.

An error in the command line itself, such as a missing argument, comes from the
argument parser. It exits `2` with its own message, with no `strata: error:`
prefix and no JSON line, also with `--json`.

`verify` with many files does not stop at a failed record. The record gets an
`ERROR` line, and its entry in the summary has the `error` object.

## Refusals of the update that strata names first

The update of the profiles of a cluster refuses a move with these codes.
`behind` and `compare --validate` name each refusal before the update. For a
rule that no validate route checks, strata prints a line before the answer of
Palette. The line is no error of strata, and the exit does not change. For the
upgrade window of a pack, strata prints the answer of the validate route. See
[The checks of an update](../internals/palette/profiles.md#the-checks-of-an-update).

| Code | What Palette does |
| --- | --- |
| `ClusterUpdateValidationFailure` | A live run saw it with HTTP `500` for a move of `kubernetes` above the upgrade window of the pack. The message is `Cluster update failure`, then the profile, the pack, and the error that the validate route gave first: `DependencyPackUpgradeNotSupported`. Strata prints that error as a `palette refuses` line. See [The upgrade dependency](../internals/palette/validate-routes.md#the-upgrade-dependency). |
| `K8sUpgradeNotSupported` | The code of Palette shows it; no live run shows it yet. It is HTTP `400` for a move of the Kubernetes pack of more than one minor version, or to a higher major version. Palette checks the upgrade window of each pack first: a live run of such a move of `kubernetes` got `ClusterUpdateValidationFailure`. The line of strata names the rule, and no code. See [A move that skips a minor version](../commands/behind.md#a-move-that-skips-a-minor-version). Palette also gives the code at the `PUT` of a draft and at the publish, for a profile version that a cluster runs: see [Drafts](../internals/palette/profiles.md#drafts). |
| `InvalidVariable` | A live run saw it with HTTP `500`, and the message named the variable. In the code of Palette, it is HTTP `500` for a required variable with no value and no default value. See [What the route does not check](../commands/compare/validate.md#what-the-route-does-not-check). |
