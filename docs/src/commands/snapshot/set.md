# A set of clusters

`tag:<key>=<value>` and `filter:<name>` name a set of clusters, and `--dir DIR`
writes one record for each. [strata snapshot](../snapshot.md) gives the options,
and [More cases](../../reference/cases/snapshot.md#a-set-of-clusters) gives the
edge cases.

```mermaid
flowchart LR
  query["tag: or filter:"] --> set["the clusters of the set<br/>in each project that the key can read"]
  set -- "--dir" --> records["one record for each cluster"]
  records -- "--prune" --> removed["the records of the clusters<br/>that the query no longer selects: removed"]
  records -- "--json" --> doc["the report: strata-set/1"]
```

The set is the clusters with a label, or the clusters that a saved tag filter selects:

```text
{{#include ../../output/fleet-snapshot.txt}}
```

`--prune` removes each cluster record of the directory whose cluster the query no longer selects, and leaves every other file:

```text
{{#include ../../output/fleet-snapshot-again.txt}}
```

## The report as JSON

`--json` writes the report to standard output as a [`strata-set/1`](../../reference/documents.md#strata-set1) document, with the file and the root or the error of each cluster:

```text
{{#include ../../output/fleet-set-json.txt}}
```

Exit `0`, or `2` when strata could not record a cluster: the line of that
cluster says why, and the other records are written. See
[Find the fleet from Palette](../../use-cases/fleet.md).
