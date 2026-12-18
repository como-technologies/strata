# JSON documents

Each document has a `schema` id and a `tool` block with `name`, `version`, and
`impl`. `impl` is `rust`, or `bash` for a record of the bash reference
implementation. A record of the first bash release has no `impl`.

`strata-diff/1`, `strata-verify-summary/1`, and `strata-chain/1` also have a
`legend`. It explains their values in words, so a program or a language model
can read them without this book. `strata schema <kind>` prints the JSON Schema
of each document. A field of a closed set in a record or in `strata-behind/1` also
takes a value of a later release. See
[A value that strata does not know](compatibility.md#a-value-that-strata-does-not-know).

An `error` in a document is the error document of [Errors](./errors.md): `kind`,
`message`, and the fields of the kind. Each time in a document is a time in RFC
3339. A time that Palette gives is empty or absent when Palette gives none. The
schema states the shape of each open field: see
[The shape of each open field](#the-shape-of-each-open-field).

| Schema id | Written by | `strata schema` |
| --- | --- | --- |
| `strata-snapshot/1` | `snapshot` | `snapshot` |
| `strata-diff/1` | `compare --json`, and `verify --json` for one file | `diff` |
| `strata-verify-summary/1` | `verify --json` for many files, or with `--summary` | `verify-summary` |
| `strata-chain/1` | `same-release --json` | `chain` |
| `strata-consumers/1` | `consumers --json` | `consumers` |
| `strata-pack-consumers/1` | `consumers pack:<name>@<version> --json` | `pack-consumers` |
| `strata-list/1` | `list --json` | `list` |
| `strata-packs/1` | `packs --json` | `packs` |
| `strata-behind/1` | `behind --json` | `behind` |
| `strata-set/1` | `snapshot --dir --json` for a `tag:` or `filter:` set | `set` |
| `strata-report/1` | `report --json` | `report` |
| `strata-preflight/1` | `preflight --json` | `preflight --schema report` |
| `strata-preflight-rules/1` | `preflight --rules --json` | `preflight --schema rules` (one section) |
| `strata-preflight-ledger/1` | the ledger of runs | `preflight --schema ledger` |
| `strata-preflight-promotion/1` | `preflight --promotion --json` | `preflight --schema promotion` |
| `strata-unknown/1` | the log of the unknown values, one line for each value | none |

`strata schema report` and `strata preflight --schema report` print two different schemas.

## The JSON Schema of a document

[`strata schema`](../commands/schema.md) prints the JSON Schema of a document.
The `schema` field is a `const` in it, so a validator refuses a document of
another id. Each `description` is plain text: a link in a doc comment shows as
a code span.

A record that an older release wrote still validates, and it keeps its root. One
case differs: a record with a variable that has `name: null`. Strata does not
read it. See [The documents](compatibility.md#the-documents).

### The shape of each open field

Some fields hold a JSON document, and not a fixed set of keys. The schema states
the shape of each one, so a validator refuses a value of another shape:

- A profile variable of a record or of a candidate has twelve fields. Only
  `name` is required.
- A segment of the path of a leaf is a string, an integer, or an object with a
  `name`.
- The `params` of a pack, and of a layer of a candidate, are an object of text.
  The one exception is `installOrder` of an app tier, which is an integer.
- A cluster record lists the keys of each tier by its name. `propertyNames`
  also takes the name of a tier of a later release.
- A cluster record lists the parts that strata could not read in
  `source.cluster.errors`. The schema names the keys, and `propertyNames` also
  takes the key of a later release.
- An `error` is an object with a `kind` and a `message`, and the fields of the
  kind. See [Errors](./errors.md).
- Each time has `format: date-time`. One time can be empty text: `recordedAt`
  of a row of `verify --summary` for a file that strata cannot read.

The schema shows the variable, the segment, the tiers, the parts that strata
could not read, and the time:

```text
{{#include ../output/schema-variable.txt}}
{{#include ../output/schema-segment.txt}}
{{#include ../output/schema-tiers.txt}}
{{#include ../output/schema-read-errors.txt}}
{{#include ../output/schema-time.txt}}
```

## strata-snapshot/1

A record of one profile version, cluster, edge host, cluster group, app
profile, or pack version. [Questions for a record](record-questions.md) gives a
`jq` line that reads these fields for each common question.

- `root`: the sha256 digest of the release. See
  [The hashes and the root](../internals/hashes.md).
- `contentDigest`: the sha256 digest of what the version is, without the ids
  that Palette gives. Two publishes of one definition can have two roots and
  one content digest. One case is a definition that holds a manifest pack.
  Another case is a second publish that takes a pack from another registry. An
  older record has no such field, and the library calculates the digest from
  the pack hashes. See
  [The content digest](../internals/hashes.md#the-content-digest).
- `source`: where the record comes from.
  - `ref`: the ref as typed, a name or a uid, without an empty part after a
    separator: `cluster:<uid>/` records `cluster:<uid>`, and
    `cluster:<uid>@pending/` records `cluster:<uid>@pending`.
    `project:<project>/<ref>` records the ref with its project, as typed.
  - `uid`, `projectUid` (empty for tenant scope), `name`, `version`,
    `cloudType`, `type`, and `tags`. `type` is `cluster`, `infra`, `add-on`, or
    `system` for a cluster profile, as Palette gives it in `v1ProfileType`.
    Strata writes `app` for an app profile and `pack` for a pack record.
  - `scope`, for a record of a profile version: `project`, `tenant`, or
    `system`, from `metadata.annotations.scope` of the profile document. A
    profile of the tenant that a request of a project records has the uid of that
    project in `projectUid`, and the scope `tenant`. It is absent in a record of a
    cluster and of a pack, and in a record of strata 0.35 and before. Not part of
    the root.
  - `template`: `published`, `draft`, `applied` for a cluster, `candidate`, or
    `registry` for a pack record. `draft` is a record of `<ref>@draft`, or of a
    version that was never published.
  - `consumers`, for a published or a draft version: `clusters[]`, the uids of
    the clusters that used the version, and `count`. A candidate, a cluster
    record, a pack record, and an app profile record have no `consumers`. The
    consumers of an app profile are app deployments, and not clusters.
  - A record of strata 0.18 or 0.19 can hold `clusterTemplates[]`. Strata
    ignores it. See
    [The cluster templates of a version](cases/snapshot.md#the-cluster-templates-of-a-version).
  - `variablesUnavailable`, only when true: Palette did not serve the variables
    endpoint, so the root is the root of a version with no variables. See
    [When Palette does not serve the variables](../internals/hashes.md#when-palette-does-not-serve-the-variables).
  - `fetchedAt`: the time of the read.
  - `paletteValidation`, only with `snapshot --validate`: `accepts`, and
    `errors[]` of `pack`, `code`, and `message`, only when it is not empty.
    `accepts` is `true` when Palette gives no error. Strata writes a record
    only when Palette takes the candidate or the packs, so a record holds
    `{"accepts": true}`. A library caller gets the errors too. Strata does not
    read a record that says `accepts` is `false` and gives no error, or that
    says `true` and gives an error. The field is not part of the root: see
    [The validate routes](../internals/palette/validate-routes.md#post-v1clusterprofilesvalidatepacks).
  - `macroValues`, only with `snapshot --macros` on a profile version: each
    user macro that the content uses. Each macro has `sha256:` of the value that
    Palette gives it at the scope of the version, or `unresolved`. A cluster
    record and a cluster group record hold them in `cluster.macroValues`. Not
    part of the root.
  - `pack`, for a pack record: the `name` and `version` of the pack, and the
    `registryUid` and `registryName` it came from. `packUid` is the uid of that
    version in the registry. `template` is `registry` and `type` is `pack`.
  - `cluster`, for a cluster record. None of its fields is part of the root.
    - `uid` and `name` of the cluster, the `profile` that
      `cluster:<cluster>/<profile>` selected, `profiles[]`, and `variables[]`.
    - `updatesPending` is `true` when Palette says that an update of a profile
      of the record waits. It is `false` when none waits. It is absent when
      strata could not read it. `errors.updatesPending` then says why.
      `pendingUpdates[]` has `profileUid`, `profile`, `message`, and `since`
      for each change that waits.
    - `repavePending` is `true` when Palette holds a repave of the cluster for
      approval, and `false` when none waits. It is absent for an edge host, a
      cluster group, and an older record. `pendingRepave`, only when a repave
      waits: `source`, `since`, and `reasons[]` with `code`, `message`, `pack`,
      and `keys`. `errors.pendingRepave` says why when strata could not read
      the repave. See
      [Whether a repave waits](../commands/snapshot/cluster.md#whether-a-repave-waits).
    - `errors`, only when strata could not read a part of the cluster that is
      beside the copy: the field and the error. The keys are `updatesPending`
      and `pendingRepave`. A key of a later release loads too. The tiers have
      `errors` in the same shape. A record of strata 0.24 and before holds
      `updatesPendingError` and `pendingRepaveError` in place of these two
      entries. Strata reads them into `errors`, and a value that is not text gives
      `snapshot-schema` with the older key in `field`, such as
      `source.cluster.pendingRepaveError`.
    - `macroValues`, only with `snapshot --macros`: each user macro that the
      content uses, with a digest. The digest is the `sha256:` of the value
      that Palette gives the macro for this cluster or cluster group. It is
      `unresolved` when Palette gives no value.
    - `labels`: the labels of the cluster, as a map. A label whose value is
      not text is not in the map: Palette gives a label as text.
    - `tiers`: each tier that the record carries, by name, each with `hash`
      and `fields`. The tiers are `applied`, `running`, `policy`, and, with
      `snapshot --shape`, `shape`. See
      [More of the cluster than its release](../commands/snapshot/cluster.md#more-of-the-cluster-than-its-release).
      The `fields` of `shape` are `cloudType`, `cloud`, and `pools[]`, by
      [The shape tier](#the-shape-tier).
      A record that an older version of strata wrote has no `cloudType`.
      A number of `fields` that its float does not hold is its text: see
      [Numbers](../internals/hashes.md#numbers).
      - `pools[]` of `shape`: each pool holds `overrideClusterAPIConfig` and
        `overrideHealthCheckConfiguration` when it sets them. A record of
        strata 0.26.0 and before holds neither.
      - `errors`, only when strata could not read a field: the field and the
        error. `fields` then does not hold the field, so the hash does not
        cover it. `errors` is not part of the hash either. A record of strata
        0.19 holds `null` for the field.
      - `systemRbacs`, only in `policy` of a cluster: each role binding of the
        system that the key reads, in the form of `rbacs`. Palette gives such a
        binding only with the subject that is the user of the key. So `fields`
        does not hold it, the hash does not cover it, and `compare` and `verify`
        do not compare it. A record of strata 0.33.0 and before holds such a
        binding in `rbacs` of `fields`. See
        [A role binding of the system](cases/snapshot.md#a-role-binding-of-the-system).
      - The schema lists the keys of `fields` for each of these four tiers. It
        also takes the name of a tier of a later release, with any `fields`.
    - The `fields` of `policy` are in
      [The policy tier](#the-policy-tier). A
      record that an older version of strata wrote holds `resources` and `rbac`
      there, in place of `rbacs` and `namespaces`. A record that strata 0.18
      wrote holds `agentUpgrades` there, in place of
      `spectroComponentsUpgradeForbidden`.
    - A cluster group carries `policy` alone. Its `fields` are `endpointType`,
      `kubernetesDistroType`, `limitConfig`, `values`, `valuesHash`,
      `valuesParseError` when the values are not YAML, and `hostClusters[]`
      with `uid` and `endpointConfig`. `values` holds `********` over each
      value whose key ends with `password`, and `valuesHash` is the hash of
      the masked values. Values with no canonical form give `values` as `null`,
      and `valuesHash` is the hash of the masked text. See
      [The policy tier of a cluster group](#the-policy-tier-of-a-cluster-group).
    - `pending`, only when true: the record is of `cluster:<cluster>@pending`,
      and holds no `updatesPending` and no `repavePending`.
    - `kind`, only for an object that is not a cluster: `edgeHost` or
      `clusterGroup`. `uid` and `name` are then those of the edge host or the
      group. `members[]`, for a cluster group: `uid`, `name`, and `projectUid`
      of each virtual cluster.
    - Each entry of `profiles[]` has `uid`, `name`, `version`, and `type`, in
      the order that
      [The order of the profiles of a cluster](../internals/palette/clusters.md#the-order-of-the-profiles-of-a-cluster)
      gives.
    - Each entry of `variables[]` has `profile`, `profileUid`, `name`,
      `value`, and `sensitive`. `verify` reads only the uids, so a rename does
      not stop it. A sensitive variable has `sensitive: true`, and no value or
      hash.
- `variables` and `variablesHash`: the profile variables, sorted by name, and
  the hash of the list. A variable has twelve fields: `name`, `displayName`,
  `description`, `format`, `defaultValue`, `regex`, `required`, `immutable`,
  `hidden`, `isSensitive`, `inputType`, and `options[]` with `label`, `value`,
  and `description`. `format` and `inputType` are as Palette gives them in
  `v1VariableFormat` and `v1VariableInputType`. A field that Palette does not
  give is `string` for `format`, `text` for `inputType`, `false` for a flag, and
  empty text for the rest. A variable with no `name` has an empty `name`. The
  schema requires `name` alone, so a candidate can give a variable with a
  `name` and a `defaultValue`.
  - `defaultValue` is as Palette gives it. A copy on a cluster holds
    `********` for each sensitive variable that is not a dropdown, also when the
    profile has no default value. `variablesHash` reads that `********` as an
    empty default value: see
    [The node hash and the root](../internals/hashes.md#the-node-hash-and-the-root).
  - `options[].default`, only when it is `true`: the option is the default of
    the variable. Palette accepts an update that gives no value to a required
    dropdown variable with such an option. A record of strata 0.33 and before
    does not have the field.
    It is outside the root, so the root of such a record stays. `behind` and
    `compare --validate` read it: see
    [What the route does not check](../commands/compare/validate.md#what-the-route-does-not-check).
- `packs[]`: one entry for each pack, in the order the profile holds them. The
  diff document sorts its packs by layer and then by name; the snapshot does
  not.
  - The identity fields: `key` (`<layer>/<name>`), `name`, `layer`, `type`,
    `tag`, `version`, `packUid`, and `registryUid`. `layer` is the layer name
    as Palette gives it in `v1PackLayer`, and `type` is the pack type as
    Palette gives it in `v1PackType`. Strata writes the layer `app` for each
    tier of an app profile. The `type` of such a tier is the type that Palette
    gives it in `v1AppTierType`.
  - `registryName`, the name of the registry of `registryUid`. The pack ref
    gives the uid alone, so strata reads the name from the registry listing
    of Palette. It is absent when the key cannot see the registry, for a pack
    with no registry, and in a record of strata 0.33 and before. It is outside
    the root: a new name of a registry changes no content. See
    [The registry of each pack](../commands/snapshot/profile-version.md#the-registry-of-each-pack).
  - `refDigest`, the digest on the pack reference, and `registryDigest`, the
    digest of the pack in the manifests document.
  - `registryProviderType`, only for a pack from an OCI registry: `pack`,
    `helm`, or `zarf`. It is the provider type of the registry, from the
    annotations of the pack reference. Palette follows a new digest in a
    different way for each:
    see [The digest of each registry kind](../internals/palette/packs.md#the-digest-of-each-registry-kind).
    It is outside the root.
  - `annotations`, only when the pack reference has the annotation `imageId`:
    that annotation alone, as Palette gives it. A bring-your-own-image OS pack
    names its machine image in `imageId`. A record keeps no other annotation,
    because an annotation can hold a secret. It is outside the root. A record
    written before this field has none. A record of strata 0.17 to 0.19 holds
    each annotation, and strata reads only `imageId` from it.
  - `invalid` and `invalidReason`, only when Palette marks the pack reference
    invalid: `true`, and the reason, as Palette gives it in `isInvalid` and
    `inValidReason`. Palette sets the flag when the registry deletes the tag of
    the pack. They are outside the root, and `snapshot` writes a warning on
    standard error for each such pack. A record written before these fields has
    neither.
  - `params`: the params of the pack on the profile, as a map of text. For an
    app tier, its properties: each name and its value. They also hold
    `installOrder`, the install order of the tier, as an integer, and
    `containerRegistryUid`, each only when Palette gives it. A param whose name
    ends with `password` holds `********`. See
    [The params of an app tier](cases/snapshot.md#the-params-of-an-app-tier).
  - `values`: the raw values YAML. Strata writes `********` over each value
    whose schema format is `password`, and over each value whose key names a
    password: see
    [Secrets in the values](../internals/palette/profiles.md#secrets-in-the-values).
    `valuesCanon`: the values as JSON with
    sorted keys, or `null` when the values do not parse (see
    [Numbers](../internals/hashes.md#numbers) for a number that is text).
    `valuesHash`: the sha256 of the canonical text of `valuesCanon` (see
    [The canonical form](../internals/hashes.md#the-canonical-form)), or of the
    trimmed text when the values do not parse. `valuesParseError`, only then:
    why.
  - `manifests[]`, sorted by name: `name`, `uid`, `digest`, `content`,
    `contentHash`, and `contentParseError` when the content does not parse.
    Each value of `data` and `stringData` of a Secret in `content` holds
    `********`. So does the `digest` of such a manifest: see
    [A Secret in the content of a manifest](../internals/palette/profiles.md#a-secret-in-the-content-of-a-manifest).
  - `images`, only when the values declare some: each image of
    `pack.content.images`, as a reference with a tag, sorted. `charts`, only
    when the values declare some: `name`, `version`, and `repo` of each chart of
    `pack.content.charts`. Both are outside the root: the values are in it. A
    record written before these fields gets them from its values when strata
    reads it.
  - `presetOptions[]`: `parameter`, `targetKey`, and `option` of each
    selection, sorted by parameter. Only a pack that strata reads from the
    registry, for a candidate or a `pack:` record, has it. The values of the
    pack must select an option of the pack template. Palette can write the
    presets of such an option into the values: see
    [Template options](candidate-file.md#template-options). It is outside the
    root.
  - No `masked`. A record of 0.25.0 and before holds it, for a pack whose
    values hold a mask. A new record does not write it, and strata ignores it
    when it reads a record. Strata finds the paths in `valuesCanon`: each value
    that is the text `********`, sorted, in the form of the value paths of
    `strata-diff/1`. Palette or strata writes that text over a secret, so the
    root covers the mask and not the secret. See
    [A secret changes in a pack value](../use-cases/masked-value.md).
  - `hash`: `identity`, `upstream`, `upstreamRaw`, `upstreamSource`,
    `authored`, and `node`. `upstreamSource` is the field that gave the upstream digest:
    `packRef.digest`, `packSummary.digest`, or `none`.

A cluster record that covers two or more profiles joins their names and versions
with `+`, for example `aws-stack+platform-addons@1.1.0+1.0.0`, and its `source.uid`
is empty. A report names such a record by the count of its profiles: see
[A side with many profiles](../commands/compare/clusters.md#a-side-with-many-profiles).
`source.cluster.profiles` names each profile with its version. A record of one
profile keeps the name, version, and uid of that profile.

### The policy tier

The `policy` tier of a cluster record holds the settings of the cluster.
[More cases of `strata snapshot`](cases/snapshot.md#the-policy-tier) gives what
strata does when Palette refuses a route of the tier.

| Field | What it holds | From |
| --- | --- | --- |
| `osPatch` | the OS patch policy | `spec.clusterConfig.machineManagementConfig.osPatchConfig` |
| `lifecycle` | whether a person paused the cluster | `spec.clusterConfig.lifecycleConfig` |
| `machineHealth` | the machine health checks | `spec.clusterConfig.machineHealthConfig` |
| `timezone` | the timezone of the scheduled tasks of the cluster | `spec.clusterConfig.timezone` |
| `fips` | the FIPS mode | `status.fips.mode` |
| `rbacs` | each role binding that is not of the system, with its `namespace`, `role`, `subjects`, and `type`. See [A role binding of the system](cases/snapshot.md#a-role-binding-of-the-system) | `GET /v1/spectroclusters/{uid}/config/rbacs` |
| `namespaces` | each namespace, with its `name`, `isRegex`, and `resourceAllocation` | `GET /v1/spectroclusters/{uid}/config/namespaces` |
| `updateWorkerPoolsInParallel` | `true` when Palette updates all the worker pools at one time, and `false` when it updates them one after the other | `spec.clusterConfig` |
| `controlPlaneHealthCheckTimeout` | how long Palette waits for a new control plane node to become ready, before it replaces the node | `spec.clusterConfig` |
| `clusterMetaAttribute` | the text that a person adds to the cluster as more data | `spec.clusterConfig` |
| `applySetting` | `DownloadAndInstall` when the cluster applies each update at once, and `DownloadAndInstallLater` when each update waits until a person applies it | `status.spcApply.actionType` |
| `spectroComponentsUpgradeForbidden` | the value of the annotation as Palette gives it. Palette sets the annotation when a person pauses the upgrades of its agent on the cluster | the annotation `spectroComponentsUpgradeForbidden` of the cluster |

The `policy` tier of the record of the cluster `payments`:

```text
{{#include ../output/tiers-policy.txt}}
```

A field that Palette does not give is `null`, empty, or `false`. When the
cluster has no annotation `spectroComponentsUpgradeForbidden`, the tier has no
field for it. The bindings and the namespaces have no uid and no time. A
binding is a set of subjects, so strata sorts the subjects of each binding, and
the bindings. When Palette answers HTTP 404 or 405 for the bindings or the
namespaces, the field is `null`, and not an empty list.

### The policy tier of a cluster group

The `policy` tier of a cluster group record holds the config that the group
gives each virtual cluster, from `spec.clustersConfig` of the group. See
[The config that a cluster group gives](../commands/snapshot/other-objects.md#the-config-that-a-cluster-group-gives).

| Field | What it holds |
| --- | --- |
| `endpointType` | how a person reaches each virtual cluster: `LoadBalancer` or `Ingress` |
| `kubernetesDistroType` | the Kubernetes distribution of each virtual cluster |
| `limitConfig` | the upper limits of each virtual cluster, as Palette gives them: `cpuMilliCore`, `memoryMiB`, `storageGiB`, and `overSubscription`, and `cpu` and `memory` in the older units |
| `values` | the values that the group applies to each virtual cluster, in canonical form, as a pack keeps its values. Each password holds `********` |
| `valuesHash` | the hash of `values`, with the mask. A comment or a change of the key order does not change it |
| `hostClusters[]` | the `uid` and the `endpointConfig` of each host cluster of the group, sorted by uid |

### The shape tier

Palette gives each cloud type its own cloud config. The `shape` tier reads the
fields of the cloud type of the cluster, and `cloudType` names that type. Each
machine pool holds its `name`, `isControlPlane`, `useControlPlaneAsWorker`,
`instanceType`, `size`, `minSize`, `maxSize`, `azs`, `labels`, `taints`,
`additionalLabels`, `additionalAnnotations`, `additionalTags`,
`nodeRepaveInterval`, `updateStrategy`, `skipK8sUpgrade`,
`overrideKubeadmConfiguration`, `overrideClusterAPIConfig`, and
`overrideHealthCheckConfiguration`. A pool that sets an override holds its key.
A pool that sets none holds no key for it.

`machinePoolProperties.archType` gives the architecture of the nodes, `amd64`
or `arm64`. The cloud part holds `overrideClusterAPIConfig`, the override of the
cluster. Where Palette holds each override is in
[Cluster tiers](../internals/palette/clusters.md#cluster-tiers).

Each cloud type adds these fields. A field that a cloud does not give is not
in the tier.

| Cloud type | Machine pool | Cloud part |
| --- | --- | --- |
| `aws` | `rootDeviceSize`, `capacityType`, `spotMarketOptions` | `region`, `sshKeyName`, `controlPlaneLoadBalancer`, `bastionDisabled` |
| `eks` | the fields of `aws`, `amiType`, `awsLaunchTemplate` | the fields of `aws`, `endpointAccess`, `addons`, `encryptionConfig` |
| `gcp`, `gke` | `rootDeviceSize`, `subnet` | `region`, `project`, `network`, `managedClusterConfig` |
| `azure`, `aks` | `osDisk`, `osType`, `osSku`, `isSystemNodePool`, `spotVMOptions` | `location`, `resourceGroup`, `subscriptionId`, `sshKey`, `vnetName`, `vnetResourceGroup`, `vnetCidrBlock`, `controlPlaneSubnet`, `workerSubnet`, `aadProfile`, `apiServerAccessProfile`, `infraLBConfig`, `enablePrivateCluster` |
| `vsphere` | `placements`: the compute cluster, the datastore, the folder, the resource pool, and the network of the pool | `placement`, `ntpServers`, `staticIp`, `sshKeys`, `controlPlaneEndpoint` |
| `edge-native` | `hosts`: the edge hosts of the pool; `osType` | `controlPlaneEndpoint`, `isTwoNodeCluster`, `ntpServers`, `overlayNetworkConfiguration`, `staticIp`, `sshKeys` |
| `maas` | `network`, `resourcePool`, `tags`, `useLxdVm` | `domain`, `enableLxdVm`, `ntpServers`, `staticIp`, `sshKeys` |
| `openstack` | `flavorConfig`, `image`, `diskGiB`, `subnet` | `region`, `project`, `domain`, `sshKeyName`, `bastionDisabled`, `network`, `subnet`, `nodeCidr`, `dnsNameservers` |
| `apache-cloudstack` | `offering`, `template`, `networks` | `project`, `zones`, `sshKeyName`, `controlPlaneEndpoint`, `syncWithCKS` |
| another type | `rootDeviceSize`, `capacityType`, `spotMarketOptions`, `amiType`, `awsLaunchTemplate` | `region`, `project`, `sshKeyName`, `controlPlaneLoadBalancer`, `bastionDisabled`, `endpointAccess`, `addons`, `managedClusterConfig` |

On another type, the tier holds the fields that an older version of strata
recorded on each cloud. So the tier of that type holds no fewer fields than
before.

The tier does not hold the ids that Palette gives each cluster: `subnetIds`,
`additionalSecurityGroups`, `vpcId`, and the `uid` of a vSphere placement. It
does not hold `instanceConfig`, which Palette calculates from the instance
type, or on CloudStack from the offering. [The shape on each cloud](cases/snapshot.md#the-shape-on-each-cloud)
shows the tier of a cluster on vSphere.

## strata-diff/1

A comparison of two sides, `a` and `b`.

- `generatedAt`: the time of the comparison.
- `legend`: the flags, each `status`, each `op`, and each impact level, in
  words.
- `a` and `b`: the `source` block of each side, as
  [strata-snapshot/1](#strata-snapshot1) gives it. A `cluster:` ref that selects
  no profile can hold only the profiles that the other side asks about. Then
  `ref` names them, as `cluster:<cluster>/<profile>`: see
  [Compare a profile version with a cluster](../commands/compare/clusters.md#compare-a-profile-version-with-a-cluster).
  - `a.projectUid` and `b.projectUid`: the project of each side. Strata reads
    a side in the project of its ref `project:<project>/<ref>`, else of
    `--project-a` or `--project-b`, else of `--project`, else of the
    configuration. A side from a record file keeps the project of the record.
    Empty is tenant scope. See
    [Two sides in two projects](./cases/compare.md#two-sides-in-two-projects).
- `same`: the roots are equal. `rootA` and `rootB` are the roots.
- `sameContent`: the roots are equal, or differ only by the pack uids of
  manifest packs and the tag names of the same builds. The variables and the
  pack order must be unchanged. `same` stays `false` in the second case.
- `editedInPlace`: both sides name the same uid and version, and the roots
  differ.
- `overwrittenInPlace`: each uid that the sides name under different versions,
  with `uid`, `name`, `versionA`, `versionB`, and `nameB` when the name changed
  too. Absent when empty.
- `summary`: `packsAdded`, `packsRemoved`, `packsChanged`, `packsUnchanged`,
  `identityChanges`, `upstreamChanges`, `authoredChanges`, `variablesChanged`,
  `imagesChanged`, `chartsChanged`, `packsInvalid`, and `maxImpact`.
  - `imagesChanged` and `chartsChanged`: each image and chart added, removed,
    or moved, across the packs.
  - `packsInvalid`: the packs that Palette marks invalid on one side or on the
    two sides.
- `variables`: `changed`, the two hashes, `diff[]` with paths
  `<variable>.<field>`, and `byName` with `added[]`, `removed[]`, and
  `changed[]`. An added or removed variable has `name`, `required`,
  `sensitive`, `hidden`, and `immutable`. A changed variable has `name` and
  `fields[]`, whose paths are relative to the variable, such as `defaultValue`.
- `clusterVariables`, only between two clusters: `changed`, and `values[]` with
  `op`, `profile`, `name`, `old`, `new`, and `sensitive`. A sensitive variable
  has no `old` or `new`. The values of each side are in `a.cluster.variables` and
  `b.cluster.variables`.
- `versionMove`: `forward` when side B has the higher version, and `back` when it
  has the lower. Absent when a side has no version, and when the two versions have
  the same precedence.
- `orderChanged`: the two sides apply their packs in a different order.
- `packs[]`: one entry for each pack key on either side, sorted by layer and then
  by name.
  - `status`: `unchanged`, `changed`, `added`, or `removed`.
  - `identity`, `upstream`, `authored`, and `paramsChanged`.
  - `tagRenamed`: only the tag name differs, for the same build.
  - `renumbered`, only when true: only the version changed, and it kept its
    numbers. The impact is then `none (renumber only)`. See
    [A renumber](./impact.md#a-renumber).
  - `versionMove`: `forward` or `back`, as at the top of the document, for the
    versions of the pack. Absent when a side has no pack, and when the two
    versions have the same precedence.
  - `mintedUidOnly`: the only difference is a pack uid that Palette mints. This
    is the case for a manifest pack, and for a pack from a registry that Palette
    does not sync.
  - `impact`: `level` and `text`.
  - `a` and `b`: `tag`, `version`, `packUid`, `registryUid`, `upstream`,
    `upstreamSource`, `valuesHash`, and `node`. `invalid` and `invalidReason`,
    only when Palette marks the pack of that side invalid.
  - `values`: `changed`, `parseable`, `changedCount`, `addedCount`,
    `removedCount`, and `diff[]`. `unified`, only with `--full` and when
    `changed` is `true`: see [The field unified](#the-field-unified).
    `versionDefaults`, only when the version of the pack moves and its values
    changed: `read`, `no-connection`, or `not-served`. `fromNewVersion` of an
    entry of `diff[]`, only when true: the value came with the new version. See
    [The values that came with the new version](./impact.md#the-values-that-came-with-the-new-version).
  - `manifests[]`: `op`, `name`, `hashA`, and `hashB`. `unified`, only with
    `--full`.
  - `images` and `charts`, only when true: the `IMAGES` and `CHARTS` flags.
    `imageChanges[]` and `chartChanges[]`, only when not empty: `op`, `name`
    (the image repository, or the chart name), `old`, and `new` (the tag or the
    version).
  - `paramChanges[]`, only when not empty: `op`, `name`, `old`, and `new` of
    each param that differs. `paramsChanged` is `true` then. For an app tier,
    the params are its properties, `installOrder`, and `containerRegistryUid`.
  - `upstreamUnknown`, only when true: a pack from a registry with no upstream
    digest on either side.
  - `masked`, only when it is not empty: the path of each value that Palette
    or strata masks on either side, sorted. An equal root does not show an
    equal secret.
- `upstreamUnknown`, only when it is not empty: the key of each such pack. An
  equal root does not show an equal archive for it.
- `macros`, only when it is not empty: each user macro that either side uses.
- `macrosChanged`, only when it is not empty: between two records with the
  digests of their macro values, each macro whose value differs.
- `imageIdsChanged`, only when it is not empty: each pack that names an image
  in `imageId` on both sides, with two different images. Each entry has `key`,
  `a`, and `b`. `compare` exits `1` for it, also when `same` is `true`.
- `clusterTiers`, only between two cluster records of one kind that carry
  tiers. It has one entry for each tier that both carry, and one for `labels`.
  Each entry has `tier`, `same`, and `diff[]` with the fields that differ. A
  difference here does not change `same`.
- `runningBehind`, only when it is not empty: each pack whose reconciled
  version differs from its profile. Strata checks each cluster side with a
  `running` tier. Each entry has `side` (`a` or `b`), `pack`, `declared`, and
  `running`.
- `paletteRepave`, only with `compare --repave`: `clusterUid`, `required`
  (Palette's `isRepaveRequired`), `reasons[]` with `code`, `message`, `pack`, and
  `keys` (the config keys that differ), and `agrees`. `agrees` is `false` when
  the most severe level of the table and Palette's answer disagree.
  `clusterTemplate`, only for a cluster that a cluster template governs, names
  the template that Palette answered for, with `uid` and `projectUid`.
- `paletteValidation`, only with `compare --validate`: `clusterUid`, `accepts`,
  and `errors[]`. `accepts` is `true` when Palette gives no error. `errors[]`,
  only when it is not empty, holds `pack`, `code`, and `message`. An error of
  the whole request has no `pack`. Strata sorts the errors and keeps one copy of
  each. Strata does not read a document that says `accepts` is `false` and
  gives no error, or that says `true` and gives an error.
- `updateChecks`, with `compare --validate`, and for two versions of one profile:
  what strata checks about the move. No validate route checks these rules.
  Absent when strata finds nothing, and for each other pair. See
  [What the route does not check](../commands/compare/validate.md#what-the-route-does-not-check)
  and [The checks of a move](../commands/compare/versions.md#the-checks-of-a-move).
  - `requiredVariables`: the required variables with no default value that the
    move adds: the profile side of `--validate`, or side B. A dropdown variable
    counts only when no option has the mark `default`, and its default value is
    not the label of an option. It has `code`, the code of the refusal of
    Palette, `InvalidVariable`, and `names[]`, the name of each variable.
    Palette refuses an update that gives such a variable no value.
  - `skippedMinor`: the move of the pack of the `k8s` layer, when it skips a
    minor version. It has `pack`, `from`, `to`, and `nextMinor`, the minor
    version to move to first, such as `1.35`. It has no `code`: the upgrade
    window of a pack can refuse the update first, with another code. See
    [What the update checks](../internals/palette/validate-routes.md#what-the-update-checks).
- `verify`, only after `verify`: `status` (`unchanged`, `drifted`, or
  `unverified`), `uid`, `recordedAt`, and `checkedAt`.
  - `upstreamUnknown`: for an `unverified` record, the packs that make it so.
  - `macrosChanged`: for a record with the digests of its macro values, each
    macro whose value moved. The status is `drifted`, also when the roots are equal.
  - `imageIdsChanged`: when the roots are equal, each pack that names another
    image in `imageId` now, with `key`, `a`, and `b`. The status is `drifted`.
  - `invalidPacks`, only when it is not empty: each pack that Palette marks
    invalid now, with `key` and `reason`. It does not change `status`: the
    content is the recorded content.
  - `overwrittenBy`: for a profile record, the `name@version` that the uid names
    now. The status is `drifted`, also when the roots are equal.
  - `renamedTo`: for a profile record, the `name@version` that the uid names
    now, when the version is the same and the name is not. The version was
    renamed. The status is `drifted`, also when the roots are equal.
  - `gone`, only when true: Palette no longer has the object of the record. For
    a profile version, an app profile, an edge host, or a cluster group, the uid
    is gone. For a cluster, the uid is gone, or the document has the state
    `Deleted` or `metadata.isDeleted`. The status is `drifted`, and each pack of
    the record is `removed`.
  - `deletedAt`: for a gone object whose document Palette keeps, the time of
    the delete, from `metadata.deletionTimestamp`.
  - `state`: for a record of a cluster, an edge host, or a cluster group, the
    state of the object now, as Palette gives it. It does not change `status`.
    - A cluster: `status.state`, such as `Running`, `Deleting`, or `Error`.
    - An edge host: `status.state`, which is `ready`, `unpaired`, or `in-use`.
    - A cluster group: `active` or `inactive`, from `status.isActive`.
  - `clusterValuesChanged`, only when it is not `0`: for a cluster record, the
    number of variable values that differ from the record.
  - `profilesOverwritten`: for a cluster record, each profile that the cluster
    runs whose uid names another version now, or no longer exists. Each entry
    has `uid`, `name`, `clusterVersion`, and `profileVersion` (empty for a uid
    that is gone). The status is `drifted`.
  - `registrySync`: for a pack record, the last sync of the registry in
    Palette. The verdict states the copy of the registry in Palette, and this
    field tells how old that copy is. It is absent when the registry does not
    sync, or when Palette does not answer. It has:
    - `lastSyncedTime`, the start of the last sync that completed. Empty when
      no sync completed.
    - `lastRunTime`, the start of the last sync.
    - `status`: `Completed`, `InProgress`, or `Failed`.
    - `message`, when Palette gives one.
    - `syncRecovery`, when a sync waits for a recovery: `syncRecoveryState`
      (`Interrupted` or `Recovering`) and `message`.
  - `registrySyncError`: for a pack record, why strata could not read the last
    sync of the registry. Palette answered with a 5xx, or the request did not
    complete. `registrySync` is then absent. It does not change `status`.
  - `who`, only with `--who` and for a drifted record that is not a pack
    record. It lists each write to the object of the record that the audit log
    of Palette holds since `recordedAt`, oldest first. For a cluster record, it
    also lists each write to a profile of `profilesOverwritten`. An empty list
    means the log holds no write since the record. Each entry has these fields:
    - `time`, `actor`, `actorUid` (for a user), and `auditUid`.
    - `actorType` and `action`, as Palette gives them in `v1AuditActor` and
      `v1AuditActionType`.
    - `summary`, when Palette gives one, and `userMsg`, the note of a person,
      when the entry has one.
    - `resource`, when Palette gives it: the `kind`, the `name`, and the `uid`
      of the object of the write.
  - `whoError`, only with `--who` and for a drifted record that is not a pack
    record: why strata could not read the audit log. Palette answered with an
    error, such as HTTP 403 or HTTP 500, or the request did not complete. `who`
    is then absent. The error does not change `status`. The text is
    `HTTP <status>: <body>`, or the message of the request that did not complete.
  - `lastModified`: when Palette last changed the object of the record, from
    `metadata.lastModifiedTimestamp` of its document. The document is the
    profile, the app profile, the cluster, the edge host, or the cluster group.
    It is absent when Palette gives no time, and for a gone object. It is also
    absent for a pack record: the pack listing gives the create time of the
    pack there. See
    [What a registry answers about a pack](../internals/palette/packs.md#what-a-registry-answers-about-a-pack).

Each changed value is a leaf with `op`, `path`, `segments`, `old`, and `new`. A
leaf is a scalar or an empty container. The path joins keys with a dot. A list
item is `[i]`. When each item of a list has a unique `name` on both sides, the
item is `[name=<value>]`. So an inserted item shows as one addition.

Strata compares each other list by the longest common run of equal items. So
one image that goes from the middle of `pack.content.images` is one `removed`
leaf, and the items after it do not show as changed. Between two runs, the items
of the two sides pair in order, and each item that has no pair is `added` or
`removed`. An item that only side A holds has its index on side A. Each other
item has its index on side B.

A scalar or an empty container against a list or a map with items is one
`changed` leaf. `old` and `new` then hold
the whole value of each side. So `tolerations: []` that gets one item is one
change of `tolerations`, and no removal.

The leaves are in the order of their paths. An index sorts as a number, so
`images[4]` comes before `images[10]`.

`segments` is the path as a list. A key is a string, an index is an integer,
and a named item is an object `{"name": ...}`. The schema gives each segment an
`anyOf` of these three types.

### The field unified

`unified` is a string: the unified diff of the raw text, as `--full` prints it.
It has no color and three lines of context. It starts with the two lines
`--- a: <key> values` and `+++ b: <key> values`. For a manifest, the lines end
with `manifest <name>` in place of `values`. The key and the name have the
escapes of
[A control character of a text of Palette](./formats.md#a-control-character-of-a-text-of-palette),
so each header is one line.

Each side of the text ends with a line break in the diff. So when one side ends
with a line break and the other does not, the last line does not show as
removed and added again. The text has no line `\ No newline at end of file`. With `compare --full --no-comments`, the text has
no line that is only a comment or only blanks.

`compare --json --full` writes the field. So does `verify --json --full`, for one
record. Without `--full`, the document has no `unified`.

- A pack with the `status` `changed` has `values.unified` when its values
  changed.
- Each entry of `manifests[]` of that pack has `unified`. An added manifest or
  a removed manifest has its text against an empty side.
- A pack with another `status` has no `unified`. `--full` prints no diff for it
  either.

The text is the text of the records. No value of a cluster variable is in it.
Palette masks a secret as `********`, and the mask stays in the text. A change
of the secret does not show, because the two sides hold the mask: see
[A secret changes in a pack value](../use-cases/masked-value.md).

## strata-verify-summary/1

- `legend.status`: `unchanged`, `drifted`, `unverified`, and `error`.
- `summary`: `records`, `unchanged`, `drifted`, `errors`, and `status`, which is
  the exit status in words. `unverified`, only when it is not `0`: the records
  whose content is the same and that hold a pack with no upstream digest.
- `records[]`: one entry for each file, in the order given. An entry has
  `path`, `status`, `name`, `version`, `subject`, `uid`, `projectUid`,
  `recordedAt`, `rootRecorded`, and `rootLive`. `rootLive` is there when strata
  read the live profile. `recordedAt` and `subject` are empty when strata could
  not read the file.
  - `subject` names the record in the words of the heading of `compare`, such
    as `aws-stack@1.1.1 on cluster payments`. A record of two or more profiles
    joins their names in `name` and their versions in `version`. Its `subject`
    gives their count, such as `4 profiles on cluster payments`.
  - A drifted record adds `maxImpact`, `packsChanged`, and the full `diff`. An
    unverified record adds the `diff`, which names the packs. With `--full`, the
    `diff` of each such record holds `unified`: see
    [The field unified](#the-field-unified).
  - A cluster record with changed variable values adds `clusterVariables`,
    whatever its status.
  - A record of a cluster, an edge host, or a cluster group adds `state`, as
    in `verify.state`, whatever its status.
  - A record adds `lastModified`, as in `verify.lastModified`, whatever its
    status.
  - A record adds `invalidPacks`, as in `verify.invalidPacks`, whatever its
    status.
  - A failed record adds `error`. See [Errors](./errors.md).

## strata-chain/1

- `legend`, and `policy`: `exact` or `registry-move`. `allowNoDigest`, only
  when true: `--allow no-digest` was given. `allowRenumber`, only when true:
  `--allow renumber` was given.
- `same`: each pair passed.
- `summary`: `pairs`, `passed`, and `failed`.
- `records[]`: `label`, `name`, `version`, `uid`, `projectUid`, and `root`.
  `projectUid` is the project of the record, and empty is tenant scope. The
  first ref is side A of `--project-a`, and the second is side B of
  `--project-b`. A ref `project:<project>/<ref>` gives its own project. The
  pair `pairs[n]` compares `records[n]` with `records[n+1]`, so these two give
  the project of each side of the pair. See
  [Two projects in one run](../commands/same-release.md#two-projects-in-one-run).
- `pairs[]`: `a`, `b`, `status` (`identical`, `same-content`, `registry-move`,
  `renumber`, `different`, or `unknown-upstream`), `rootA`, `rootB`,
  `packsRepinned`, `packsRetagged`, and `reasons[]`. A pack that names another
  image in `imageId` on each side makes the pair `different`, also when the
  roots are equal.
  - `renumbers[]`, only with `--allow renumber` and when it is not empty: each
    pack whose version alone changed, with `key`, `name`, `old`, and `new`.
    `preReleaseToFinal`, only when true: `new` is the final version of the
    pre-release `old`, in Semantic Versioning. A pair that fails for another
    reason lists its renumbers too. See
    [A release under new version numbers](../commands/same-release.md#a-release-under-new-version-numbers).
  - `archivesCompared`, only when it is not empty: the key of each pack of
    `renumbers[]` whose two archives strata compared. They hold the same files.
    `pack.json` differs only by its `version`, or the `Chart.yaml` of a Helm
    chart only by its line `version`. See
    [The archives of the two builds](../commands/same-release.md#the-archives-of-the-two-builds).
  - `archivesChanged[]`, only when it is not empty: each pack of `renumbers[]`
    whose two archives differ in another file, with `key` and `files[]`. The
    pair is then `different`, and `reasons[]` names the files too.
  - `archivesNotReadable[]`, only when it is not empty: each pack of
    `renumbers[]` whose file in the download of a side is no archive, or is
    missing. The list names the pack once for each such side, with `key`, the
    `version` of that side, and `reason`.
    `reason` gives the size of the file, and the start of its text when it is
    text. Else it gives the error of the read. For a file that the list of the
    download names and the download does not hold, it is
    `the download does not hold <path>`. The pair is then `different`, and
    `reasons[]` names the pack too.
  - `archivesNotCompared`, only when it is not empty: the key of each pack of
    `renumbers[]` whose archive can differ, and whose archives strata did not
    compare. Its digest changed, or Palette gives none. Palette serves no
    archive of the pack, or a record is no published version.
    A manifest pack has no archive, so it is never in the list.
  - `upstreamUnknown`, only when it is not empty: the packs with no upstream
    digest, also when `--allow no-digest` accepts them.
  - `mintedUidOnly`, only when it is not empty: the packs whose only difference
    is a pack uid that Palette mints. This is the case for a manifest pack, and
    for a pack from a registry that Palette does not sync.
  - `masked[]`, only when it is not empty: `key` and `paths` of each pack with
    a masked value, on either side. It does not change `status`.
  - `macrosChanged`, only when it is not empty: when both records hold the
    digests of their macro values, each macro whose value differs. It does not
    change `status`.
  - `macrosNotCompared`, only when it is not empty: when a record holds no
    digests, each macro that the content of either record uses.
- `labels[]`, only with `--labels`: each label `<name>@<version>` that two or
  more profile versions answer in the projects, by label. It is empty when each
  label names one version. See
  [Find each label with two contents](../commands/same-release.md#find-each-label-with-two-contents).
  - `label`, and `same`: strata read each version, and each one is the same
    release as the first.
  - `versions[]`: `uid`, and `scope` when the profile search gives it. A version
    of the tenant or of the system comes first. Then the versions of the
    projects follow, by project name.
  - `project` of a version: `name` and `uid`, only for a version of a project.
  - `root` of a version, when strata read it. `status` and `reasons[]` give the
    compare with the first version that strata read, as `pairs[]` gives them.
    The first version has neither. `error`, when strata could not read the
    version.
- `projects[]`, only with `--labels`: `name` and `uid` of each project that
  strata searched, by name.
- `unread[]`, only with `--labels` and when it is not empty: each project whose
  profile versions strata could not read. It has `uid`, `name`, `denied`, and
  `error`, as `projectsRead.unread[]` of `strata-consumers/1`.
- With `--labels`, `records[]` and `pairs[]` are empty. `summary` counts the
  compares of the versions of the labels. `same` is true when each label passed,
  and strata read each project and each version.

## strata-consumers/1

- `profile`: `uid`, `name`, and `version`. `type`, only for an app profile:
  `app`. The schema gives `type` the six profile types: `cluster`, `infra`,
  `add-on`, `system`, `app`, and `pack`.
  - `scope`, when the document of the profile or of the app profile gives it:
    `project`, `tenant`, or `system`.
  - `projectUid` and `projectName`, only for a profile of a project: the one
    project whose clusters or app deployments can use it. `projectName` is there
    when strata could read the project listing.
- `count`: the number of consumers. Exit `1` when it is not `0`. Exit `0` when
  it is `0` and each reading succeeded. Exit `2` when it is `0` and a reading
  failed. A failed reading is `error`, `groupsError`, or an `unread` that is not
  `0` in `clustersRead`, or `error` in `edgeHostsRead`. It is also a project that
  `projectsRead` did not check.
- `overwritten`: the number of consumers whose copy names another version.
- `consumers[]`: `kind`, `uid`, `name`, `projectUid`, `state`, `version`, and
  `error` when strata cannot read the cluster or the app deployment. `kind` is
  `cluster`, `edgehost`, `template`, or `app` for an app deployment.
  `projectName` joins them when strata could read the project listing. Strata
  reads the listing of the tenant first, so a consumer in another project has a
  name too. The names and the projects come from `status.inUseClusters` of the
  profile, from `status.inUseClusterTemplates` for a cluster template, and from
  `status.inUseApps` of an app profile. `unlisted`, only when true: the
  profile did not list the consumer, and the second reading or an app
  deployment listing found it.
  - `state`: `status.state` of the cluster, as Palette gives it in
    `v1ClusterState`, or `unknown` when strata cannot read the cluster. A
    cluster template has an empty `state` and an empty `version`.
- `clustersRead`: the second reading.
  - `resolved`: `search` when strata asked the cluster search for the clusters
    that run a version of the profile, by its name. It is `listing` when the
    search of Palette takes no `clusterProfiles` and strata read each cluster
    of the listing.
  - `read`: the cluster documents read, one for each cluster that the search or
    the listing names and the consumer list does not.
  - `unread`: the clusters of those that strata could not read.
  - `error`: why strata could not read the search or the cluster listing. Then
    `read` is `0`. For an app profile of the tenant or of the system, it is the
    error of the page of the search at tenant scope. Then strata listed no
    project.
  - `groups`, only when not zero: the cluster groups that pin the version,
    whose virtual clusters strata read.
  - `members`, only when not zero: the virtual clusters of those groups that
    strata read, which also count in `read` or `unread`.
  - `membersUnread`, only when not zero: the virtual clusters of `members` that
    strata could not read, which also count in `unread`.
  - `membersFound`, only when not zero: the virtual clusters of `members` that
    run the version. Each one is in `consumers[]` with `unlisted`.
  - `groupsError`: why strata could not read the cluster groups, or one of
    them.
  - `skipped`, only when true: `--list-only` asked for no second reading, or
    the profile is an app profile.
  - `reason`, only for an app profile: why strata listed no app deployment
    beside the consumer list. It is empty with `--list-only`, and when strata
    listed them: the listings are in `projectsRead`.
- `edgeHostsRead`: `read`, the edge hosts that the searches listed, each one
  time, and `error`, why strata could not list them. Then no edge host counts.
  `skipped` and `reason`, only for an app profile: strata reads no edge host,
  and why.
- `projectsRead`: the projects of the tenant listing that strata searched one by
  one. It is there for a profile of the tenant or of the system. For an app
  profile, it names each project whose app deployments strata listed. It is not
  there with `--list-only`. See
  [A profile of the tenant](../commands/consumers.md#a-profile-of-the-tenant).
  - `read`: the projects of the listing, each one that strata searched or
    could not search. For an app profile, strata listed their app deployments.
  - `unread`, only when not empty: each project whose search failed, with
    `uid`, `name`, `denied`, and `error`. `denied` is `true` when Palette
    answered with a denial, such as `ResourceAccessDenied`. When the cluster
    search at tenant scope failed with an error that is not a denial, strata
    searched no project. Then each project of the listing is here, with that
    error.
  - `tenantError`: why Palette refused the cluster search at tenant scope. Then
    the listing holds only the projects of the roles of the key, so a project
    outside it is not checked. For an app profile, strata sends one page of the
    search for this answer only.
  - `error`: why strata could not read the project listing of the tenant. Then
    strata searched no project one by one. For a library caller whose
    `connect` gives no client of the tenant, it is the error of `connect`.

## strata-pack-consumers/1

`strata consumers pack:<name>@<version> --json` writes it: the profile versions
in the scope that pin the pack version, and the consumers of each one.

- `pack`: `name` and `version`. `registry`, only when the ref names a
  registry, by name or by uid. Then only a pin from that registry counts.
- `count`: the number of consumers of all the profile versions. Exit `1` when
  it is not `0`. Exit `0` when it is `0` and each reading succeeded. Exit `2`
  when it is `0` and a reading failed.
- `profiles[]`: one entry for each profile version that pins the pack version,
  by name and then by version.
  - `ref`, `uid`, `name`, and `version` of the profile version. `scope` when
    the document of the profile gives it.
  - `layer`, `registry`, and `registryUid` of the pin. `registry` is absent
    when the key cannot see the registry.
  - `consumers`: the [`strata-consumers/1`](#strata-consumers1) document of
    the version, as `strata consumers <uid> --json` writes it.
  - `error`: why strata could not read the profile document or its consumers.
    A version whose document strata could not read can pin the pack, so it
    stays, with no `consumers`. Such a version is a failed reading.

## strata-list/1

- `projectUid` and `projectName`: the scope. With `--tag` or `--filter`, the
  scope is the tenant, or the project of `--project` or `--project-name`.
- `pack`: the `--pack` text, when given.
- `cluster`: the `--cluster` text, when given.
- `query`, with `--tag` or `--filter`: `tags[]` and `filter`, as given.
  `resolved`: `search` when the search of Palette found the clusters, and
  `listing` when strata matched the labels of the listing itself.
  `queryFilter`, with `--filter`: the saved filter, as `filters[]` gives it.
- `includesVirtual`, with clusters: `true` when strata asked the search of
  Palette for the virtual clusters, so `clusters[]` holds them. `false` when
  Palette has no search, or its search takes no `environment`: the list then
  holds no virtual cluster.
- `profiles[]`, `clusters[]`, `projects[]`, `filters[]`, and `registries[]`: only the
  kinds that were listed. A kind that was listed and holds nothing is `[]`.
  Profiles come by name and then by version. Clusters, projects, and registries
  come by name.
  - A profile: `ref`, `name`, `version`, `uid`, `cloudType`, and `scope`.
    `scope` is `project`, `tenant`, or `system`.
    - `scope` is absent when Palette has no profile search, or when strata
      could not read the document of the version with `--detail`.
    - With `--detail`, also `type`, `consumers`, `published`, and `packs[]` with
      `layer`, `name`, `tag`, `version`, `registryUid`, and `registry`, or
      `error`.
    - `registryUid` is the uid of the registry that the version takes the pack
      from, and `registry` is its name, from the registry listing. Each is
      absent when it is empty: a pack with no registry has neither, and a
      registry that the key cannot see has no `registry`. A document of strata
      0.33 and before has neither.
    - `consumers` is the number of consumers that the profile document names:
      its clusters, and the cluster templates that link the version.
      `consumersByKind` gives the count of each kind, `clusters` and
      `templates`. In strata 0.20 and before, `consumers` counted the clusters
      alone.
    - `published` is the `status.isPublished` of the version. When it is
      `false`, nobody published it, and `packs[]` holds the packs of its draft.
    - `type` and `packs[]` come from the template that a record of the version
      reads. This is the published template when it has packs, and the draft
      when it has none. `type` is a profile type, or the text of a type of a
      later release.
  - A cluster: `ref`, `name`, `uid`, `state`, `cloudType`, `clusterType`, and
    `projectUid`.
    - `state` is `status.state` of the cluster, as Palette gives it in
      `v1ClusterState`. `clusterType` is the type as Palette lists it.
      `PureManage` is a cluster that Palette built. `AlloyMonitor`,
      `AlloyAssist`, and `AlloyExtend` are clusters that a person imported.
      `clusterType` is absent when the listing gave none.
    - `projectName` joins the fields when strata could read the project
      listing. `labels`: the labels of the cluster, as a map; a tag with no
      value has the value `spectro__tag`.
    - `virtual`, for a virtual cluster alone: `clusterGroup` and `hostCluster`,
      each with `uid` and `name`, as the search names them. `name` is absent
      when Palette gives none, and `hostCluster` is absent for a group of the
      system.
    - With `--detail`, the entry also has `profiles[]`, or `error`. Each entry
      of `profiles[]` has the `uid`, `name`, `version`, and `type` of a profile
      that the cluster applies.
    - With `--detail`, the entry also has `updatesPending` and
      `pendingUpdates[]`, as a cluster record gives them. `updatesPending` is
      absent when strata could not read the notifications.
  - A project: `name` and `uid`.
  - A saved tag filter: `name`, `uid`, `conjunction` (`and` or `or`), and
    `conditions[]`. Each condition has `key`, `values[]`, and `negation` when
    true. `values[]` is empty when the key alone must be there.
  - A registry: `name`, `uid`, and `kind`. `kind` is `pack`, `helm`, or `oci`,
    or the text of a kind of a later Palette release. It is absent when the
    registry listing names no kind. A document of strata 0.33 and before has no
    `registries[]`.
- `errors`: each kind that strata could not read, by its name: `profiles`,
  `clusters`, `projects`, `filters`, or `registries`. The value is the error,
  with the fields of an [error](./errors.md). The kind is then absent, and the
  exit is `2`. The field is absent when strata read each kind. See
  [A kind that the key cannot read](../commands/list.md#a-kind-that-the-key-cannot-read).

## strata-packs/1

- `name`: the pack that was asked for, and `cloud` when `--cloud` was given.
- `registries[]`: one entry per registry that has the pack, with `registry`,
  `registryUid`, `layer`, and `versions[]`. `layer` is the layer that the
  listing gives a version, else the layer that the registry route gives the
  pack. A record of a version reads it in the same order. Palette does not
  serve a version that has no tag in the answer of the registry. That version
  is not in `versions[]`, unless Spectro Cloud retired it as `disabled` or
  `deleted`. See [The FIPS rule](../internals/palette/packs.md#the-fips-rule).
  - A version: `version`, `packUid`, `digest`, `type`, `cloudTypes[]` in name
    order, `tags[]` with the exact tag first, and `latest`.
    - `latest` is true for the version that `pack:<name>@latest` records, of the
      versions the command listed. That is the highest version that is not a
      pre-release, by the order of Semantic Versioning. A registry that has no
      version that is not a pre-release gives its highest pre-release. With
      `--cloud`, `latest` is true for that version among the versions for that
      cloud. With `--cloud`, the ref can record another version: see
      [Which version is the newest](../commands/packs.md#which-version-is-the-newest).
    - `type` is `spectro`, `helm`, or `oci`. A version that the listing gives
      no type is `spectro`, as its record says.
    - `state` is `deprecated`, `disabled`, or `deleted` from `system_state` of
      the listing, or `disabled` for a version with the mark of Spectro Cloud.
      See [Pack states](../internals/palette/packs.md#pack-states). Strata
      omits the field when the listing gives none.
    - `digest` is empty when the registry gives none.
    - `paletteLatest`, only when true: the version that Palette calls the
      latest, from `metadata.annotations.latestVersion` of the listing.
      `--latest` keeps it too.
    - `listed`: when Palette first listed the version, from
      `metadata.creationTimestamp` of the listing. It is absent when the
      listing gives no time.
  - `versionsOffered`: how many versions of the pack the registry offers, before
    `--latest` or `--cloud` cut the list.
  - `tagsUnavailable`: `true` when Palette lists the pack under the registry and
    then answers 404 for its tags, also with the `states` query. Only the
    versions that Spectro Cloud retired as `disabled` or `deleted` come from
    the listing, with no tags. When it is `false`, strata omits the field.
  - `state`: the state that every version in the registry has, when they all
    have the same one. Strata omits the field otherwise.
  - `noDigests`: `true` when the registry gives no digest for each version of
    the pack, before `--latest` or `--cloud` cut the list. When it is `false`,
    strata omits the field.

## strata-behind/1

- `records[]`: the record files read, in the order given. `since`: with
  `--since`, when the previous report was written.
- `pins[]`: one entry for each pack, registry, pinned version, and tag, in the
  order of the pack name. With `--pin`, the list holds the entries of that pack
  only. Each entry has:
  - `name`, `layer`, `registry`, `registryUid`, `version`, and `tag`.
  - `floating`, only when true: the tag is a floating tag. `resolved`: the
    version that the tag names now. When it is above `version`, it is in
    `newer`, and the pin is behind.
  - `pinnedState`: `deprecated`, `disabled`, or `deleted`, as `state` of
    `strata-packs/1`. It is `absent` when the registry no longer lists the
    pinned version, or does not serve it in this tenant.
  - `pinnedBy[]`: `path` and `subject` of each record that pins it. `subject` is the
    title of the record. A record of more than one profile, such as a cluster, also
    gives `owner`. It is the title with only the profile that holds the pack, as
    `aws-stack@1.0.0 on cluster payments`. It comes from the tier `running` of the
    record, so it is absent when that tier does not name the pack.
  - `newer[]`: the newer versions that a person can move to, newest first, by
    the order of Semantic Versioning. A pre-release is a newer version of a pin that
    is not a pre-release only with `--pre-release`. Each has:
    - `version`.
    - `state`, when the registry gives one.
    - `paletteLatest`, when Palette calls it the latest.
    - `listed`.
    - `drops[]`, the architectures of the pinned version that it does not
      support.
  - `behind`: `true` when `newer` is not empty.
  - `nextPatch`, for a pin that is behind a newer minor version: the newest
    version in `newer` of the minor version of the pin. It is absent when the
    newest version is of the minor version of the pin, and when the version of
    the pin does not parse. It is also absent when `newer` has no version of the
    minor version of the pin. See
    [The next patch](./cases/behind.md#the-next-patch).
  - `bump`, for a pin that is behind, unless `--no-impact`: `to`, the newest
    version, `impact`, the impact level, and `flags[]`. `flags[]` holds
    `IDENTITY`, `UPSTREAM`, `AUTHORED`, `IMAGES`, or `CHARTS` for each change.
    - `paletteValidation`: the answer of Palette about the move. The answer holds
      the errors for each record that pins the pack in the project of the pin.
      - `accepts` is `true` when Palette gives no error. `errors[]` is there
        only when it is not empty.
      - Each error has `code` and `message`, and `pack` when it names a pack. It
        has `clusters[]` when it is about clusters. For a cluster record, this
        is the cluster of the record. For a profile version, these are the
        clusters that run the version and that the message names.
      - It is absent when strata can ask no record of the pin. It is also
        absent when a request failed or strata did not ask a record of another
        project, and no answer holds an error.
      - Strata does not read a document that says `accepts` is `false` and
        gives no error, or that says `true` and gives an error.
    - `paletteValidationError`: the message, when a request to Palette failed or
      strata did not ask a record of another project. An example is
      `1 record of project prod was not asked`. The pin stays behind.
    - `updateChecks`: what strata checks about the move beside the answer of
      Palette, with the fields of `updateChecks` of
      [strata-diff/1](#strata-diff1). For a pin of the `k8s` layer, it holds
      `skippedMinor` when the move skips a minor version. `skippedMinor` then
      also has `nextStep`: the newest version of `nextMinor` in the registry.
      Absent when strata finds nothing. See
      [A move that skips a minor version](./cases/behind.md#a-move-that-skips-a-minor-version).
  - `carriers[]`, for a pin that is behind: one entry for each profile version that
    holds the pin and has a newer version. A version holds the pin when a record of
    the pin holds the version, and its template holds the pack. Absent when there is
    none, and with `--pin`. See
    [The newer profile version that carries a newer pack](../commands/behind.md#the-newer-profile-version-that-carries-a-newer-pack).
    Each entry has:
    - `profile`, `version`, and `uid`: the profile version that holds the pin.
    - `carrier`: the newest of its newer versions that pins a newer version of the
      pack. It has `version` and `uid`, of the profile version, and `packVersion`,
      the version of the pack that it pins. Absent when no newer version does.
    - `error`, when strata could not read a newer version. `carrier` is then
      absent, and the pin stays behind.
  - `arrived[]`, with `--since`: the newer versions that the previous report
    did not know. Absent when the previous report had no pin of the pack in
    that registry.
  - `error`, when strata could not check the pin.
  - `registrySync`, for a pin that is current whose registry did not complete
    its last sync: the last sync, with the fields of `verify.registrySync` in
    [strata-diff/1](#strata-diff1). The copy of the registry in Palette is
    then the copy of an earlier sync, and `current` is against that copy.
    Absent for a pin that is behind, when the last sync completed, when the
    registry does not sync, and when Palette does not answer.
  - `registrySyncError`, for a pin that is current: why strata could not read
    the last sync of the registry. `registrySync` is then absent, and the pin
    stays current.
- `profiles[]`: one entry for each profile version that the records hold, in the
  order of the name and then of the version. A record of a profile version holds
  that version. A record of a cluster, an edge host, or a cluster group holds each
  profile that it runs. Absent when the records hold none, and with `--pin`. See
  [Newer versions of a profile](../commands/behind.md#newer-versions-of-a-profile).
  Each entry has:
  - `name`, `version`, and `uid`.
  - `scope`: `project`, `tenant`, or `system`, from the document of the version.
    Absent when strata could not read the document, or the document does not give it.
  - `pinnedBy[]`: `path` and `subject` of each record that holds it. `owner` is
    there for a record of more than one profile: the title with only this profile
    version.
  - `newer[]`: the newer published versions of the profile, newest first, by the
    order of the pins. Palette lists the versions of the same name in the scope
    of the version. Each has `version`, `uid`, and `created` on the newest one:
    when Palette created that version.
  - `behind`: `true` when `newer` is not empty.
  - `bump`, for a version that is behind, unless `--no-impact`: what a move to
    the newest version does, from `compare` of the two versions. See
    [The move to the newest profile version](../commands/behind.md#the-move-to-the-newest-profile-version).
    - `to`, the newest version, and `impact`, the most severe impact level of the
      comparison.
    - `flags[]`: each flag that a pack of the comparison holds, in the order of
      the legend.
    - `packs[]`: each pack that the move changes, adds, or removes, in the order
      of `compare`. Each has `key`, `status` (`changed`, `added`, or `removed`),
      `from` and `to`, its versions on the two sides, and `flags[]` when it is not
      empty. `from` is absent for a pack that the move adds, and `to` for a pack
      that it removes.
      `valuesChanged` is there, only when true, for a pack whose values change.
    - `updateChecks`: the required variables that the newest version adds, and
      the skip of a minor version of Kubernetes, as for a pin. `skippedMinor`
      has no `nextStep`. Absent when strata finds nothing.
    - A bump of a profile version has no `paletteValidation`: strata does not
      ask Palette about the move of a profile.
  - `gone`, only when true: Palette no longer holds the version.
  - `error`, when strata could not read the versions, or could not compare the
    move.
- `summary`: `pins`, `behind`, `floating`, `errors`, and `arrived`. Also
  `profiles`, `profilesBehind`, and `profileErrors`, the counts of `profiles[]`.
  Each of these three is absent when it is 0. `behind` counts each pin with a newer
  version, also a pin in `errors` whose comparison failed. The first line of the
  report counts such a pin as `not checked` alone: see
  [The pins that are behind](../commands/behind.md#the-pins-that-are-behind).

## strata-set/1

The report of `snapshot tag:<key>=<value> --dir DIR` or
`snapshot filter:<name> --dir DIR`. See
[A set of clusters](../commands/snapshot/set.md).

- `query`: `tags[]` and `filter`, as `strata-list/1` gives them. `resolved`:
  `search` or `listing`, as in `strata-list/1`.
- `summary`: `clusters`, the clusters that the query selects, `recorded`,
  `failed`, and `removed`. The exit code is `2` when `failed` is not `0`.
- `records[]`: one entry for each cluster of the set, by name.
  - `cluster`: the cluster, as a cluster of `strata-list/1`.
  - `path`: the file of its record.
  - `root`: the root of the record that strata wrote. `error`, in place of
    `root`: why strata could not record the cluster. See [Errors](./errors.md).
  - `secretLikeVariables`, only when the record has one: each variable that the
    record holds in clear and whose name reads as a secret. An item gives the
    `profile` and the `name`, and no value. See
    [A name that reads as a secret](cases/snapshot.md#a-name-that-reads-as-a-secret).
- `removed[]`: with `--prune`, each record file that strata removed.

## strata-report/1

The report of `strata report`: the values that Palette gave and that this release of strata does
not know. See [strata report](../commands/report.md) and
[What strata can report](./report.md).

- `schema`: `strata-report/1`.
- `unknown[]`: one entry for each different line of the log, in the order of `set`, `value`, and
  `route`. An entry has the fields of [`strata-unknown/1`](#strata-unknown1) except `schema`, and
  the field `count`.
  - `strata`, `set`, `value`, and `route`: as in the line of the log.
  - `count`: how many lines of the log are this entry. The endpoint refuses a count above 1,000,000.

The report has no `tool` block and no time, because the log has none. A log with no line gives
`unknown: []`. An entry holds no name, no uid, no host, no free text, and no value of a pack.

The send of the report posts this document to the endpoint, and the endpoint takes this document
alone. It refuses a field that is not in the list, as `strata report` does for the log. A new field
takes a new id: see [The documents](./compatibility.md#the-documents). The page
[Send the report by itself](./report.md#send-the-report-by-itself) says more on the send.


## strata-preflight/1

The report of `strata preflight`: each rule that applies to the engine, and
what it answered.

- `subject`: `cloud`, `release` when given, `source` (a file, `cluster:<uid>`,
  or both with a change), `name` of the cluster, and `clusterUid` for an
  existing cluster.
- `options`: `tiers` that ran, `strict`, `offline`, and `ready` when given.
  `offline` is true when the run read nothing from Palette, as with `--offline`.
- `checks[]`: one entry for each rule, in the order of the catalog.
  - `id`, `title`, `section`, `tier`, `level`, `severity`, `status`.
  - `verdict`: `passed`, `failed`, `not-checked`, `not-run`, `skipped`, or
    `error`. `not-run` is a check that applies and did not run: a tier not asked
    for, no key, or `--no-exec`; it counts against the readiness.
  - `messages[]`: one for each failure, or the reason for another verdict. A
    message holds a mark in place of each value of a variable, such as
    `[value of pod_cidr]`. See
    [The values in a message](../commands/preflight/report.md#the-values-in-a-message).
  - `elapsedMs`, and `ran`, the request or the command the check ran, with
    `answer`, its HTTP status or exit code. A check with a second command shows
    both commands in `ran`, with `; ` between them. Then `answer` has the exit
    code of each command in the same order, such as `exit 0; exit 254`.
  - `requests[]`: one entry for each request, with `method`, `path`, and
    `answer`. A rule with `each` has one entry for each item, in the order of
    the list, and no `ran` and no `answer` of its own. A check of kind `exec`
    with `palette` has one entry, the read of Palette, beside `ran` and `answer`.
  - `reproduce[]`: the lines a person runs to see the same thing, and none for a
    check with `SKIP`. Each line
    reads, and changes nothing, with one exception. At `validate/repave`,
    Palette can save the address of the console of a pack of virtual
    machines. A line that sends that route says so in a comment. A line that
    reads Palette sends the key in a config of `curl`, and in no argument: see
    [The reproduce lines](./preflight-rules.md#the-reproduce-lines). A line
    that starts with `#` is words: see
    [A value that is empty or not there](./preflight-rules.md#a-value-that-is-empty-or-not-there).
  - `fix` with `owner` and `text`; `evidence[]` with `kind`, `ref`, `note`.
    `owner` is `palette`, `provider`, `lab`, `strata`, `operator`, or `none`.
    `kind` is `run`, `source`, `doc`, or `report`. An entry with an empty
    reference has no `ref`, and an entry with no note has no `note`.
  - `confidence`, when the ledger has runs of the rule on this engine: `catch`,
    `clean`, `bar`, `meetsBar`, `runs[]`, and `olderRuns`. `catch` and `clean` each have
    `correct`, `total`, `rate`, and `lowerBound`. `olderRuns` is the number of runs
    of older releases, and of runs with no release, that the counts omit. It is
    `0` when the run names no `--release`.
  - `countsAsFailure`: true when this entry makes the exit code `1`.
  - `failedRequest`, for a check that gave `error` at a request: the request to
    Palette that failed, with `method` and `path`. The messages give the error.
    The text forms show the error of one request once, with the checks that it
    stopped. Added in 0.34.0.
- `sections[]`: the scorecard, one line for each section with a row for the
  engine. A line has `rows`, `seen`, `withCheck`, `preflight`, `withRuns`,
  `weakestBound`, `ran`, `passed`, `failed`, `probeFailed`, `warned`, `notRun`,
  `notChecked`, and `readiness`. `failed` is the counted failures,
  `probeFailed` the probes that failed and do not count, and `warned` the
  warnings, as in `summary`. The counts of the sections add to the counts of
  `summary`. Before 0.34.0, `failed` counted all three.
- `summary`: the counts, `notRunReasons` (each reason with its count),
  `readiness`, `exitCode`, and one line, `verdict`. `counted` is the number of
  counted checks that ran: a preflight check of severity `fail`, or a probe of
  severity `fail` with `--strict`. When it is `0`, the verdict starts with
  `NOT COUNTED`, and not with `OK`. Added in 0.34.0.
- `options`: `tiers`, `strict`, `offline`, `ready`, `outDir` when `--out` was given, and
  `outWorld`, true when `--world` wrote `world.json` and `entity.json` into `outDir`.
- `legend`: what each verdict, level, tier, and exit code means.

[The rule format](./preflight-rules.md) states the section file, the ledger,
and the fixtures.

## strata-preflight-promotion/1

The report of `strata preflight --promotion`: the level of each rule against the
runs of the ledger. See [Confidence and promotion](../commands/preflight/promotion.md).

- `release`, when the run names `--release`: the release whose runs count. With no
  `release`, each run counts.
- `rules[]`: one entry for each rule with a check. With a `release`, a rule that
  does not apply to it has no entry.
  - `id`, `section`, `tier`, `level` (the level of the rule file), and `earned`
    (the level that the runs give).
  - `advice`: `promote`, `demote`, or empty when the level and the runs agree.
  - `confidence[]`: one entry for each engine that has a run of the rule. An entry has
    `engine`, `release`, `catch`, `clean`, `bar`, `meetsBar`, `runs[]`, and
    `olderRuns`, as in `strata-preflight/1`. With no `release`, one entry for
    each engine and release.
- `disagreements`: the rules with `advice`. The exit code is `1` when it is not `0`.

## strata-unknown/1

One line of the log of the unknown values. No command prints it. Strata appends it to
`strata-unknown.jsonl` in the state folder of the user. It writes one line for each value of a
closed set that Palette gives and this release does not know. See
[The note for a value that Palette gives](compatibility.md#the-note-for-a-value-that-palette-gives).

A line is one JSON object with only these fields:

- `schema`: `strata-unknown/1`.
- `strata`: the version of strata that read the value.
- `set`: the name of the closed set, as `strata schema` names its definition. Examples are
  `PackState`, `OciProvider`, and `ProfileType`.
- `value`: the text of the value. It is one word of printable ASCII, from `!` to `~`, with no space.
  Each space and each other character becomes `?`. Strata cuts a value of more than 64 characters to 61 characters and `...`.
- `route`: the template of the route that gave the value, such as `/v1/clusterprofiles/{uid}`. It
  never holds the uid of a real request.

A line holds no name, no uid, no host, no free text, and no value of a pack. A test fails on each
other field.
