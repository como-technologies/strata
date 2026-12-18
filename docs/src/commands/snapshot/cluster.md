# A cluster

`cluster:<cluster>` records every profile that a cluster runs, and
`cluster:<cluster>/<profile>` one of them. The record also carries what Palette
reports of the cluster beside its profiles, and what waits for it.
[strata snapshot](../snapshot.md) gives the options, and
[More cases](../../reference/cases/snapshot.md#a-cluster) gives the edge cases.

## What a cluster record holds

A cluster record holds what the cluster runs, and what Palette gives of the
cluster beside it. The root covers only what the cluster runs:

```mermaid
flowchart LR
  record["a cluster record"]
  subgraph covered["the root covers"]
    profiles["each profile that the cluster runs"]
    packs["each pack of the copy:<br/>its values and its manifests"]
  end
  subgraph beside["source.cluster: outside the root"]
    values["variables: the value<br/>of each variable"]
    tiers["tiers: applied, running,<br/>policy, shape"]
    waits["updatesPending,<br/>repavePending"]
    labels["labels"]
    macros["macroValues,<br/>with --macros"]
  end
  record --> profiles --> packs
  record --> values
  record --> tiers
  record --> waits
  record --> labels
  record --> macros
```

| Part | The root covers it |
| --- | --- |
| Each profile that the record covers, with each pack of the copy, as a record of a profile version holds it. [The order of the profiles of a cluster](../../internals/palette/clusters.md#the-order-of-the-profiles-of-a-cluster) gives their order. | yes |
| `source.cluster.variables`: the value that the cluster gives each variable of these profiles. See [Clusters give variables different values](../../use-cases/cluster-values.md). | no |
| The labels, the tiers, the updates and the repave that wait, and, with `--macros`, the digest of each macro value | no |

The record keeps the uid of the cluster, so `verify` finds a renamed cluster.
The values of each pack hold the masks of a profile record: see
[Secrets in the values](../../internals/palette/profiles.md#secrets-in-the-values).
Strata writes no value of a sensitive variable, and no hash of it.

> **Mark a variable that holds a secret as sensitive in Palette.** Palette then
> gives `********` in place of its value. For a dropdown variable, Palette gives
> the label of the option. The record holds no value of a sensitive variable. If
> the variable stays as it is, keep the record in the object store, and not in
> the repository: see [Where to keep a record](profile-version.md#where-to-keep-a-record).

A cluster that runs a recorded version has the root of that record, here `088136c929bd` of `aws-stack@1.1.1`:

```text
{{#include ../../output/snapshot-cluster.txt}}
{{#include ../../output/snapshot-cluster-source.txt}}
```

A variable that nobody marked sensitive is in the record in clear, and a note names it when its name reads as a secret:

```text
{{#include ../../output/secret-record.txt}}
```

## More of the cluster than its release

| Tier | What it holds | From |
| --- | --- | --- |
| `applied` | `spcHash` and `spcInfraHash`: the hashes that Palette computes of the spec it applied to the cluster. `spcHash` is its own for each cluster, so between two clusters `compare` reads `spcInfraHash` alone | the cluster document |
| `running` | each pack that the cluster reconciled, with its version and profile uid | the cluster document, `status.packs` |
| `policy` | the OS patch policy, the lifecycle, the machine health, the timezone, and the FIPS mode. Also the role bindings, the namespaces, and how the cluster takes an update. See [The policy tier](../../reference/documents.md#the-policy-tier) | the cluster document, and two more requests: the role bindings and the namespaces |
| `shape` | the cloud type; each machine pool, with its instance type, size, zones, labels, taints, architecture, and overrides; and the cloud part that a person chooses. See [The shape tier](../../reference/documents.md#the-shape-tier) | the cloud config: one more request, with `--shape` |
| `policy` of a cluster group | the config that the group gives each virtual cluster. See [The config that a cluster group gives](other-objects.md#the-config-that-a-cluster-group-gives) | the cluster group |

`verify` and `compare` name each tier that differs, and each field in it, and a tier difference does not change their exit:

```text
{{#include ../../output/tiers-verify-search-lines.txt}}
```

## Whether an update waits

| Field of `source.cluster` | What it holds |
| --- | --- |
| `updatesPending` | `true` when an update of a profile that the record covers waits, and `false` when none waits. When a person edits the profile in place, the copy stays, and Palette tells the cluster that an update waits. |
| `pendingUpdates[]` | For each change that waits: `profileUid`, `profile`, the `message` that Palette gives, such as `Manifest 'x' is updated in the pack 'x(x)'`, and `since`. What Palette says for each kind of change is in [Cluster copies](../../internals/palette/clusters.md#cluster-copies). |
| `errors.updatesPending` | Why strata could not read it. `updatesPending` is then absent, and the record is still taken. A tier holds its read errors in its own `errors`, in the same shape. |

## Whether a repave waits

| Field of `source.cluster` | What it holds |
| --- | --- |
| `repavePending` | `true` when the cluster document says `status.repave.state: Pending`, and `false` when no repave waits. Palette holds such a repave until a person approves it: see [Macros](../../internals/palette/profiles.md#macros). |
| `pendingRepave` | Only when a repave waits. `source` is what started the repave, such as `hubble` when Palette found the change. `since` is the time of the state. `reasons[]` has the `code`, the `message`, the `pack`, and the `keys` that differ, for each reason that Palette gives. |
| `errors.pendingRepave` | The HTTP error of the request of the repave, in place of `pendingRepave`. Strata still writes the record. |

`compare` and `verify` name the repave that waits:

```text
{{#include ../../output/repave-waits-verify-lines.txt}}
{{#include ../../output/repave-waits-json.txt}}
```

## What a waiting update changes

| Part of a record of `cluster:<cluster>@pending` | What to know |
| --- | --- |
| The profiles | The profiles that the cluster runs after it takes the update that waits, and not the copies that it runs now. Palette gives each profile of the cluster, and puts the profile as it is now in place of each profile that a waiting notification names. So the pending record covers the whole cluster, as a cluster record does. |
| The manifests | They come from the profile: the cluster holds no copy of them yet. |
| The variable values | A profile that the cluster does not run yet has no variable values on the cluster, so the record holds none for it. |
| `pending` | `true`. The record holds no `updatesPending` and no `repavePending`: these are statements about the cluster as it runs now. |
| The root | When no update waits, the pending record has the root of the cluster. |
| Its use | Compare the cluster with the pending record before anybody accepts the update. |

Here the update brings one change, the reclaim policy of the CSI pack:

```text
{{#include ../../output/edited-pending-record.txt}}
{{#include ../../output/edited-pending.txt}}
```

## Macros

| Record | The value of each macro | The field of its digest |
| --- | --- | --- |
| A cluster | the value that the cluster gets | `source.cluster.macroValues` |
| A profile version | the value that Palette gives at the scope of the version, with no cluster | `source.macroValues` |
| A cluster group | the value that Palette gives for the group | `source.cluster.macroValues`, as a cluster record does |

`--macros` records the digest of the value that Palette gives each macro that the content uses, with one more request:

```text
{{#include ../../output/macros-record.txt}}
{{#include ../../output/macros-digests.txt}}
```

`verify` on a record with the digests reads the values again, and reports each macro that has another value now:

```text
{{#include ../../output/macros-verify-cluster.txt}}
```

A record holds the text with the name of a macro, `{{.spectro.macro.<name>}}`,
so the root covers the name and not the value. The record holds `sha256:` of
each value, and not the value: a macro can hold a secret. `unresolved` is a
macro that Palette gives no value. The digests are not part of the root.

`compare` of two records with the digests names each macro that differs, and
exits `1`, also when the roots are equal. `same-release` names each macro that
differs too, and keeps the result of the pair: see
[A macro has another value in each project](../../reference/cases/same-release.md#a-macro-has-another-value-in-each-project).
What Palette does with a running cluster when a macro changes is in
[Macros](../../internals/palette/profiles.md#macros).
