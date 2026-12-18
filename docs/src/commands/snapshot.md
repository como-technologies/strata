# strata snapshot

Record a profile version, a cluster, an edge host, a cluster group, an app
profile, or a pack version in a snapshot file. You can also record each cluster
of a set in a directory. `compare`, `same-release`, `verify`, and `behind` read
the file later.

```mermaid
flowchart LR
  ref["a ref: a profile version, a cluster,<br/>an edge host, a cluster group,<br/>an app profile, or a pack version"]
  set["tag: or filter:"]
  saved["--from-raw: the saved answers"]
  candidate["--from-candidate: a candidate file"]
  snapshot["strata snapshot"]
  record["a record<br/>strata-snapshot/1"]
  dir["--dir: one record<br/>for each cluster"]
  readers["compare, same-release,<br/>verify, behind"]
  ref --> snapshot
  saved --> snapshot
  candidate --> snapshot
  set --> snapshot
  snapshot --> record
  snapshot --> dir
  record --> readers
  dir --> readers
```

## What snapshot reads

| Page | What it holds |
| --- | --- |
| [A profile version or a pack version](snapshot/profile-version.md) | `<name>@<version>`, `<name>@latest`, and `pack:<name>@<version>`: the record of a release, and where to keep it. |
| [A cluster](snapshot/cluster.md) | `cluster:<cluster>`: the record, its tiers, what waits for the cluster, `@pending`, and `--macros`. |
| [Edge hosts, cluster groups, and app profiles](snapshot/other-objects.md) | `edgehost:`, `clustergroup:`, and `appprofile:`, and the config of a cluster group. |
| [A set of clusters](snapshot/set.md) | `tag:` and `filter:`, with `--dir`, `--prune`, and `--json`. |
| [A record with no network](snapshot/no-network.md) | `--raw-dir`, `--from-raw`, and `--from-candidate`. |
| [More cases of `strata snapshot`](../reference/cases/snapshot.md) | The edge cases. |

The examples use the project `dev`, which holds `aws-stack@1.1.0` and
`aws-stack@1.1.1`. The cluster `payments` runs 1.1.1.

## What to expect

| Case | What happens |
| --- | --- |
| The exit | `0`, or `2` on an error. |
| No `-o` | The snapshot goes to standard output. |
| `-o releases/1.1.0/dev.json` | Strata makes the directory that the path names, so a release directory needs no `mkdir` first. |
| A profile version with no published template | Strata reads its draft: see [The draft of a version](snapshot/profile-version.md#the-draft-of-a-version). |
| A variable in clear whose name reads as a secret | A note names it. The exit does not change: see [What a cluster record holds](snapshot/cluster.md#what-a-cluster-record-holds). |
| An option with a ref or an option that it does not take | A `usage` error: see [The options of the command](../reference/cases/snapshot.md#the-options-of-the-command). |

## Options

The help of the command:

```text
{{#include ../output/help-snapshot.txt}}
```

| Option | What it does, or its page |
| --- | --- |
| `-o`, `--output` | Writes the record to a file. |
| `--project`, `--project-name` | [The project of a record](../reference/cases/snapshot.md#the-project-of-a-record) |
| `--raw-dir`, `--from-raw`, `--from-candidate` | [A record with no network](snapshot/no-network.md) |
| `--validate` | [Ask Palette before you publish](candidate.md#ask-palette-before-you-publish) |
| `--compact` | Writes the JSON on one line: the record, or the document of a set. |
| `--macros` | [Macros](snapshot/cluster.md#macros) |
| `--shape` | [More of the cluster than its release](snapshot/cluster.md#more-of-the-cluster-than-its-release) |
| `--dir`, `--prune`, `--format`, `--json` | [A set of clusters](snapshot/set.md) |
| `-q`, `--quiet` | Drops the progress messages. |
