# Edge hosts, cluster groups, and app profiles

Three more objects of Palette hold profiles, and strata records each.
[strata snapshot](../snapshot.md) gives the options, and
[More cases](../../reference/cases/snapshot.md#edge-hosts-cluster-groups-and-app-profiles)
gives the edge cases.

## What each record holds

| Ref | What the record holds | Use case |
| --- | --- | --- |
| `edgehost:<host>` | The profiles bound to an edge host, as for a cluster. The record says `kind: edgeHost`. | [A profile runs on edge hosts](../../use-cases/edge-hosts.md) |
| `clustergroup:<group>` | The profiles that a cluster group pins for its virtual clusters, and the virtual clusters in `members[]`. The record says `kind: clusterGroup`. With `--macros`, it also holds the digest of each macro that its packs use, from the values that Palette gives for the group: see [Macros](cluster.md#macros). | [A cluster group pins a profile](../../use-cases/cluster-groups.md) |
| `appprofile:<name>@<version>` | An app profile: each tier is a pack in the layer `app`, and the properties of a tier are its params. `source.type` is `app`. A tier has no digest. | [An app profile is updated in place](../../use-cases/app-profiles.md) |

An edge host and a cluster group give no variable values, so their records hold
the variable definitions of each profile, as a profile record does. So a record
of an edge host has the root of the profile bound to it.

## The config that a cluster group gives

A cluster group gives each of its virtual clusters a config. The config holds
the limits of CPU, memory, and storage, the endpoint, the Kubernetes
distribution, and values in YAML. The record of the group keeps the config in
the `policy` tier of `source.cluster.tiers`, from `spec.clustersConfig` of the
group. [The policy tier of a cluster group](../../reference/documents.md#the-policy-tier-of-a-cluster-group)
gives each field. The tier is not part of the root.

## Record each object

Each ref records its object, and the last line of each gives its root:

```text
{{#include ../../output/edge-record.txt}}
{{#include ../../output/group-record.txt}}
{{#include ../../output/app-record.txt}}
```

The record of the group keeps the config of the group in its `policy` tier:

```text
{{#include ../../output/group-policy.txt}}
```

`verify` of the record reads the group again and names each field that changed, here 4 cores for each virtual cluster in place of 6:

```text
{{#include ../../output/group-policy-verify.txt}}
```

`compare` of two records of a group does the same. The pin is the same, so the
root is the same and the exit is `0`. A live run of
[cluster-group.sh](../../development/live-runs.md#cluster-groupsh) gives the
same report for the same change.
