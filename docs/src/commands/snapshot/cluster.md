# A cluster

`cluster:<cluster>` records every profile that a cluster runs, and
`cluster:<cluster>/<profile>` one of them. The record also carries the tiers of
the cluster, whether an update waits for it, and, with `--macros`, the digests
of its macro values. [strata snapshot](../snapshot.md) gives the other
subjects, what to expect, and the options.

## Record what a cluster runs

```text
{{#include ../../output/snapshot-cluster.txt}}
{{#include ../../output/snapshot-cluster-source.txt}}
```

A cluster that runs a recorded version has the root of that record: here
`088136c929bd`, the root of `aws-stack@1.1.1`. `cluster:<cluster>` records every
profile that the cluster runs, in the order that strata gives them: see
[The order of the profiles of a cluster](../../internals/palette/clusters.md#the-order-of-the-profiles-of-a-cluster).
`cluster:<cluster>/<profile>` records one. The record keeps the uid of the
cluster, so `verify` finds a renamed cluster.

`source.cluster.variables` holds the value that the cluster gives each
variable: see [What a cluster record holds](#what-a-cluster-record-holds). The
values are not part of the root. See [Clusters give variables different values](../../use-cases/cluster-values.md).

## What a cluster record holds

A cluster record holds what the cluster runs, and what Palette gives of the
cluster beside it:

- each profile that the record covers, with each pack of the copy, as a record
  of a profile version holds it. The root covers these.
- `source.cluster.variables`: the value that the cluster gives each variable of
  these profiles. The root does not cover the values.
- the labels, the tiers, the updates and the repave that wait, and, with
  `--macros`, the digest of each macro value. The root covers none of these.

The values of each pack hold the masks of a profile record. Strata reads the
schema of each pack, and writes `********` over each value whose format is
`password`: see
[Secrets in the values](../../internals/palette/profiles.md#secrets-in-the-values).
So a profile record and the record of a cluster that runs it hold the same
mask.

Palette gives the value of each variable that nobody marked sensitive, and
strata writes it as it is. Strata writes no value of a sensitive variable, and
no hash of it. So a credential in a variable that nobody marked sensitive is in
the record in clear:

```text
{{#include ../../output/secret-values.txt}}
```

When the name of such a variable reads as a secret, `snapshot` writes a note on
standard error. The note names the variable as `<profile>.<variable>`, and
never gives its value:

```text
{{#include ../../output/secret-record.txt}}
```

A name reads as a secret when it holds `secret`, `password`, `passwd`, or
`token`, in upper case or lower case. A name that holds `api` or `private`, and
then `key`, reads as a secret too. The two words can have one character between
them, as in `api_key`. A value counts when it is not empty and holds no
template, `{{`.

The name is only a guess, so the note changes no exit and no root. Strata
examines the names of the variables, and not the text of a value. So a secret
in a variable with another name gets no note. Strata does not examine the
values of a pack: there, the same words name many settings that are no secret.
`-q` hides the note. A set of clusters names the variables in its report: see
[The report as JSON](set.md#the-report-as-json).

> **Mark a variable that holds a secret as sensitive in Palette.** Palette then
> gives `********` in place of its value. For a dropdown variable, Palette gives
> the label of the option. The record holds no value of a sensitive variable. If
> the variable stays as it is, keep the record in the object store, and not in
> the repository: see [Where to keep a record](profile-version.md#where-to-keep-a-record).

## More of the cluster than its release

A cluster record also keeps what Palette reports of the cluster beside its
profiles, in tiers. Each tier has its own hash, and none is part of the root:

| Tier | What it holds | From |
| --- | --- | --- |
| `applied` | `spcHash` and `spcInfraHash`: the hashes that Palette computes of the spec it applied to the cluster. `spcHash` is its own for each cluster, so between two clusters `compare` reads `spcInfraHash` alone | the cluster document |
| `running` | each pack that the cluster reconciled, with its version and profile uid | the cluster document, `status.packs` |
| `policy` | the OS patch policy, the lifecycle, the machine health, the timezone, and the FIPS mode. Also the role bindings, the namespaces, and how the cluster takes an update. See [The policy tier](#the-policy-tier) | the cluster document, and two more requests: the role bindings and the namespaces |
| `shape` | the cloud type; each machine pool, with its instance type, size, zones, labels, taints, architecture, and overrides; and the cloud part that a person chooses. See [The shape on each cloud](#the-shape-on-each-cloud) | the cloud config: one more request, with `--shape` |

A record of a cluster group carries a `policy` tier of its own: the config
that the group gives each virtual cluster. See
[The config that a cluster group gives](other-objects.md#the-config-that-a-cluster-group-gives).

The record also keeps the labels of the cluster, in `source.cluster.labels`.
A tier is in the record only when Palette gives the part of the document that
it reads. So a record names the tiers that it carries.

`compare` of two cluster records names each tier that differs, and each field in
it. See [Two clusters on one release differ](../../use-cases/cluster-tiers.md).
A tier difference does not change the exit of `compare` or `verify`.

## The policy tier

The `policy` tier holds the settings of the cluster:

| Field | What it holds | From |
| --- | --- | --- |
| `osPatch` | the OS patch policy | `spec.clusterConfig.machineManagementConfig.osPatchConfig` |
| `lifecycle` | whether a person paused the cluster | `spec.clusterConfig.lifecycleConfig` |
| `machineHealth` | the machine health checks | `spec.clusterConfig.machineHealthConfig` |
| `timezone` | the timezone of the scheduled tasks of the cluster | `spec.clusterConfig.timezone` |
| `fips` | the FIPS mode | `status.fips.mode` |
| `rbacs` | each role binding that is not of the system, with its `namespace`, `role`, `subjects`, and `type`. See [A role binding of the system](#a-role-binding-of-the-system) | `GET /v1/spectroclusters/{uid}/config/rbacs` |
| `namespaces` | each namespace, with its `name`, `isRegex`, and `resourceAllocation` | `GET /v1/spectroclusters/{uid}/config/namespaces` |
| `updateWorkerPoolsInParallel` | `true` when Palette updates all the worker pools at one time, and `false` when it updates them one after the other | `spec.clusterConfig` |
| `controlPlaneHealthCheckTimeout` | how long Palette waits for a new control plane node to become ready, before it replaces the node | `spec.clusterConfig` |
| `clusterMetaAttribute` | the text that a person adds to the cluster as more data | `spec.clusterConfig` |
| `applySetting` | `DownloadAndInstall` when the cluster applies each update at once, and `DownloadAndInstallLater` when each update waits until a person applies it | `status.spcApply.actionType` |
| `spectroComponentsUpgradeForbidden` | the value of the annotation as Palette gives it. Palette sets the annotation when a person pauses the upgrades of its agent on the cluster | the annotation `spectroComponentsUpgradeForbidden` of the cluster |

```text
{{#include ../../output/tiers-policy.txt}}
```

A field that Palette does not give is `null`, empty, or `false`. When the
cluster has no annotation `spectroComponentsUpgradeForbidden`, the tier has no
field for it. The bindings
and the namespaces have no uid and no time. A binding is a set of subjects, so strata
sorts the subjects of each binding, and the bindings. When Palette answers
HTTP 404 or 405 for the bindings or the namespaces, the field is `null`, and
not an empty list.

When Palette answers another HTTP error for the bindings or the namespaces,
strata still writes the record, and the exit is 0. The tier does not hold the
field, so its hash does not cover it. `errors` of the tier holds the error.
Strata asks again after an HTTP 5xx, so it records an HTTP 500 only after the last retry.
A 5xx with the code of a refusal gets no retry: see
[Refusals that strata does not send again](../../reference/errors.md#refusals-that-strata-does-not-send-again).

Here Palette refuses the role bindings of the cluster `payments` with HTTP 500
and the code `OperationForbidden`. This is its answer to a key whose role does
not give `cluster.get`: see
[Cluster tiers](../../internals/palette/clusters.md#cluster-tiers).

```text
{{#include ../../output/tiers-forbidden-record.txt}}
```

```text
{{#include ../../output/tiers-forbidden-errors.txt}}
```

An error is not a change of the cluster. `compare` and `verify` do not compare
a field that one of the two records could not read, and a note names it:

```text
{{#include ../../output/tiers-forbidden-verify.txt}}
```

A person can edit the subjects of a binding, or the quota of a namespace, and
the uid stays. The hash of the tier changes, and `compare` and `verify` name
the field. Here a person added the user `fred@example.com` to the binding of
the cluster `search`:

```text
{{#include ../../output/tiers-verify-search-lines.txt}}
```

Stage 5 of [tiers.sh](../../development/live-runs.md#tierssh) changes the
subject of a binding on a live cluster, and `compare` and `verify` name it.

A record that an older version of strata wrote holds `resources` and `rbac` in
place of `rbacs` and `namespaces`. They are the references to the bindings and
the namespaces, with their uids. When one of two records holds them, `compare` and
`verify` compare only `osPatch`, `lifecycle`, `machineHealth`, `timezone`, and
`fips`. So the older record still verifies. Record the cluster again to compare
all the fields.

A record that strata 0.18 wrote holds `agentUpgrades`, with the value `allowed`
or `paused`, in place of `spectroComponentsUpgradeForbidden`. When only one of
two records holds it, `compare` and `verify` compare each other field, and not
these two. So the older record still verifies. Two records of strata 0.18
compare on each field.

### A role binding of the system

Palette can give a cluster a role binding of the system: an item of the
bindings route with `spec.isSystem` true. Palette gives each binding of such an
item only with the subject that is the user of the key. So the keys of two
users read different bindings for one cluster: see
[Cluster tiers](../../internals/palette/clusters.md#cluster-tiers).

Strata keeps each such binding out of `rbacs`, so the hash of the tier does not
cover it. The tier names each one in `systemRbacs`, beside `fields`, in the
form of `rbacs`. `compare` and `verify` do not compare `systemRbacs`. So a
pipeline can write a record with its key, and a job can verify it with the key
of another user.

Here fred and wilma record the cluster `payments`, each with a key of their
own. The two records have one hash of the policy tier. Each record names the
binding of the system that its key reads:

```text
{{#include ../../output/tiers-system.txt}}
```

`compare` of the two records finds no change of a tier:

```text
{{#include ../../output/tiers-system-compare-lines.txt}}
```

A record of strata 0.33.0 and before holds a binding of the system in `rbacs`.
`verify` of such a record names the policy tier at that binding, and the exit
does not change. Record the cluster again. Stage 10 of
[tiers.sh](../../development/live-runs.md#tierssh) records a cluster with such a
binding with the keys of two users.

## The shape on each cloud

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
[Cluster tiers](../../internals/palette/clusters.md#cluster-tiers).

A change of an override on a pool shows in `compare` as a change of the shape
tier. It names the field, such as
`shape.pools[name=worker-pool].overrideHealthCheckConfiguration`. It changes no
root.

When the document of the cluster names no cloud config, `--shape` has nothing
to read. It stops with the error `no-cloud-config`, and writes no record.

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
type, or on CloudStack from the offering. Here the cluster `lab` runs on
vSphere:

```text
{{#include ../../output/shape-vsphere-record.txt}}
{{#include ../../output/shape-vsphere.txt}}
```

A record that an older version of strata wrote has no `cloudType`. When one of
two records has none, `compare` and `verify` compare only the fields that the
older record holds. So the older record still verifies. Record the cluster
again to compare all the fields of its cloud.

## Whether an update waits

A cluster runs its own copy of each profile. When a person edits the profile in
place, the copy stays, and Palette tells the cluster that an update waits. The
record carries that statement in `source.cluster`:

- `updatesPending`: `true` when an update of a profile that the record covers
  waits, and `false` when none waits.
- `pendingUpdates[]`: for each change that waits, `profileUid`, `profile`, the
  `message` that Palette gives, such as `Manifest 'x' is updated in the pack
  'x(x)'`, and `since`.
- `errors.updatesPending`: why strata could not read it. `updatesPending` is then
  absent, and the record is still taken. A tier holds its read errors in its own
  `errors`, in the same shape: see [The policy tier](#the-policy-tier).

These fields are not part of the root: they are Palette's statement about the
copy, and the copy is the same with or without them. `compare` and `list
clusters --detail` say when a cluster is behind. What Palette says for each
kind of change is in
[Cluster copies](../../internals/palette/clusters.md#cluster-copies).

## Whether a repave waits

Palette can hold a repave of a cluster until a person approves it. A new value
of a macro in a field that repaves the cluster does this. While the repave
waits, Palette refuses an update of the profiles of the cluster, and a delete
of the cluster stays in `Deleting`. The record carries the repave in
`source.cluster`:

- `repavePending`: `true` when the cluster document says
  `status.repave.state: Pending`, and `false` when no repave waits.
- `pendingRepave`: only when a repave waits. `source` is what started the
  repave, such as `hubble` when Palette found the change. `since` is the time
  of the state. `reasons[]` has the `code`, the `message`, the `pack`, and the
  `keys` that differ, for each reason that Palette gives.

Strata reads `GET /v1/spectroclusters/{uid}/repave/status` only when a repave
waits. That answer holds the values of the pack on each side of the change.
The record keeps the names of the keys, and no value. When Palette answers that
request with an HTTP error, strata still writes the record.
`errors.pendingRepave` then holds the error in place of `pendingRepave`, and the
note of `compare` and `verify` gives it in place of the reasons.

These fields are not part of the root: the copy that the cluster runs is the
same. `compare` and `verify` name the repave that waits:

```text
{{#include ../../output/repave-waits-verify-lines.txt}}
```

```text
{{#include ../../output/repave-waits-json.txt}}
```

What Palette does is in
[Macros](../../internals/palette/profiles.md#macros).

## What a waiting update changes

`cluster:<cluster>@pending` records the profiles that the cluster runs after it
takes the update that waits, and not the copies that it runs now. Compare the
two before anybody accepts the update:

```text
{{#include ../../output/edited-pending-record.txt}}
{{#include ../../output/edited-pending.txt}}
```

Here the update brings one change: the reclaim policy of the CSI pack. The
record says `pending: true`, and it holds no `updatesPending` and no
`repavePending`: these are statements about the cluster as it runs now. When no
update waits, the pending record has the root of the cluster.

- Palette gives each profile of the cluster, and puts the profile as it is now
  in place of each profile that a waiting notification names. So the pending
  record covers the whole cluster, as a cluster record does.
- The manifests of each profile come from the profile: the cluster holds no
  copy of them yet.
- A profile that the cluster does not run yet has no variable values on the
  cluster, so the record holds none for it.
- `verify` of a pending record reads the update that waits again. Once the
  cluster takes the update, nothing waits, and the cluster runs the root of the
  pending record: a live run shows it. See
  [Cluster copies](../../internals/palette/clusters.md#cluster-copies).

## Macros

A macro is a name and a value that a tenant or a project defines. The values
and the manifests of a profile can read one as `{{.spectro.macro.<name>}}`, and
Palette gives it its value when it applies the profile. A record holds the text
with the name, so the root covers the name and not the value. An edit of a
macro does not move the root. Each report names the macros that the content
uses.

`--macros` records the value that Palette gives each of them. It costs one
request. For a cluster, the value is the one that the cluster gets:

```text
{{#include ../../output/macros-record.txt}}
{{#include ../../output/macros-digests.txt}}
```

For a profile version, the value is the one that Palette gives at the scope of
the version, with no cluster. The record holds the digests in
`source.macroValues`:

```text
{{#include ../../output/macros-record-version.txt}}
{{#include ../../output/macros-digests-version.txt}}
```

For a cluster group, the value is the one that Palette gives for the group. The
record holds the digests in `source.cluster.macroValues`, as a cluster record
does:

```text
{{#include ../../output/macros-record-group.txt}}
{{#include ../../output/macros-digests-group.txt}}
```

The record holds `sha256:` of each value, and not the value: a macro can hold
a secret. `unresolved` is a macro that Palette gives no value. The digests are
not part of the root. When the macro gets another value, a record of the
version without the digests still verifies, and names the macro:

```text
{{#include ../../output/macros-verify-release.txt}}
```

`verify` on a record with the digests reads the values again, and reports each
macro that has another value now. A cluster record:

```text
{{#include ../../output/macros-verify-cluster.txt}}
```

A record of the version:

```text
{{#include ../../output/macros-verify-version.txt}}
```

A record of the cluster group:

```text
{{#include ../../output/macros-verify-group.txt}}
```

`compare` of two records with the digests names each macro that differs, and
exits `1`, also when the roots are equal. `same-release` names each macro that
differs too, and keeps the result of the pair: see
[A macro has another value in each project](../../reference/cases/same-release.md#a-macro-has-another-value-in-each-project).
What Palette does with a
running cluster when a macro changes is in
[Macros](../../internals/palette/profiles.md#macros).
