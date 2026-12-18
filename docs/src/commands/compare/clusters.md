# Two clusters

Compare two clusters, a cluster with the update that waits for it, a profile
version with a cluster, or a cluster group with a member.

## What a cluster side holds

A cluster can run many profiles. A `cluster:` ref that selects no profile
holds the profiles that the other side asks about:

| The other side | The cluster side holds |
| --- | --- |
| A version of a cluster profile | Only the profile that the version replaces: the profile with its uid, else with its name. A version of another name that builds a cluster replaces the profile that builds the cluster. |
| A version of an add-on that the cluster does not run | Each profile of the cluster: the move adds the add-on, so it replaces no profile. |
| A cluster group | Only the profiles that the group pins. |
| A cluster | Each profile: two clusters stay whole. |

A `cluster:<cluster>/<profile>` ref keeps its own selection.

## Compare two clusters by more than the release

Two cluster records of one kind also compare each tier that both carry, and their labels, with a line for each field that differs:

```text
{{#include ../../output/tiers-differ-lines.txt}}
```

## Compare a cluster with the update that waits

`cluster:<cluster>@pending` is the cluster after it takes the update that waits, so the compare shows what the update changes before anybody accepts it:

```text
{{#include ../../output/edited-pending.txt}}
```

## Compare a profile version with a cluster

Here `payments` runs four profiles, and the question is whether it runs `aws-stack@1.1.0` of the record:

```text
{{#include ../../output/cluster-identical.txt}}
```

## A side with many profiles

The heading names a side with two or more profiles by their count:

```text
{{#include ../../output/cluster-all-profiles-lines.txt}}
```

## Compare a cluster group with a member

`tenant-a` runs one more profile of its own, and the comparison omits it, because the question is whether the member runs the pin:

```text
{{#include ../../output/group-compare.txt}}
```

[More cases](../../reference/cases/compare.md#two-clusters) gives the other
cases of two clusters.
