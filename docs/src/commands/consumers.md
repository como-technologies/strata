# strata consumers

List the clusters, the edge hosts, and the cluster templates that use a profile
version, or the app deployments that use an app profile version. Strata always
reads the list from Palette. Palette refuses the delete of a version while one
of them uses it: see
[What the delete of a version checks](../internals/palette/profiles.md#what-the-delete-of-a-version-checks),
and [App profiles](../internals/palette/other-objects.md#app-profiles).

## How strata finds the consumers

```mermaid
flowchart LR
  version["profile version"]
  list["the consumer list<br/>and the templates of the profile"]
  search["the cluster search,<br/>or the cluster listing"]
  groups["the cluster groups<br/>that pin the version"]
  edge["the edge host search"]
  projects["each project, for a<br/>profile of the tenant"]
  answer{"a consumer?"}
  version --> list
  version --> search
  version --> groups
  version --> edge
  version --> projects
  list --> answer
  search --> answer
  groups --> answer
  edge --> answer
  projects --> answer
  answer -- "yes" --> one["exit 1"]
  answer -- "no, and each reading succeeded" --> zero["exit 0"]
  answer -- "no, and a reading failed" --> two["exit 2"]
```

The consumer list of Palette can omit a cluster that runs the version, so
strata also reads beside the list.
[How strata finds each consumer](../reference/cases/consumers.md#how-strata-finds-each-consumer)
gives each reading.

## A version in use

In the project `dev`, the clusters `payments` and `search` run `aws-stack@1.1.0`, so the exit is `1`:

```text
{{#include ../output/retire-in-use.txt}}
```

| Part of a line | What it gives |
| --- | --- |
| The ref | `cluster:<uid>` names the kind, and a copy of it pastes back into `strata snapshot` or `strata compare`. |
| The name and the state | The name of the cluster, and its state. |
| The project | The name of the project, or its uid when strata could not read the project listing. Strata reads the names from the project listing of the tenant, so a consumer in another project shows the name of its project too. `--json` gives the uid in `projectUid` and the name in `projectName`. |
| The block `searched:` | One row for each reading, with what it found: see [What strata searched](../reference/cases/consumers.md#what-strata-searched). |
| The line `scope:` | The scope of the profile: see [A profile of the tenant](#a-profile-of-the-tenant). |

## A version that no cluster uses

No cluster uses `aws-stack@1.0.0`, so the exit is `0`, and the cluster search names two clusters of other versions:

```text
{{#include ../output/retire-free.txt}}
```

Use the exit status as a gate before a delete, as [Retire a version](../use-cases/retire.md) does:

```text
{{#include ../output/retire-gate.txt}}
```

## A profile of the tenant

| Scope of the profile | Who can use it |
| --- | --- |
| A project | Only the clusters of its own project, as the line `scope:` says. |
| The tenant or the system | Each project of the tenant. The searches at tenant scope give only the projects where a role of the key gives the listing. So for such a profile, strata also searches each project of the tenant listing for its clusters and its edge hosts. |

For `aws-stack@2.0.0`, a profile of the tenant with the projects `dev`, `prod`, and `staging`, the line `scope:` counts the projects that strata searched:

```text
{{#include ../output/retire-tenant.txt}}
```

When the role of the key gives no listing in `staging`, Palette refuses that search with HTTP 500 and the code `ResourceAccessDenied`:

```text
{{#include ../output/retire-tenant-denied.txt}}
```

| Case | What to know |
| --- | --- |
| The exit | `2`. A consumer in `staging` can be missing, so the answer is not "nothing uses it". |
| The line `NOT CHECKED` | It names each project that strata could not search. |
| A gate before a delete | Palette refuses the delete of a version that a cluster of any project uses, also of a project that the key cannot read. Give the gate a key that reads each project of the tenant. |

## Edge hosts

A profile bound to an edge host is a consumer too, and its line starts with the ref of the edge host, `edgehost:<uid>`:

```text
{{#include ../output/edge-consumers.txt}}
```

## Cluster templates

A cluster template that links the version is a consumer too, also when no cluster runs the version:

```text
{{#include ../output/retire-template.txt}}
```

## App profiles

The consumers of an app profile version are its app deployments, and the line of each one ends with `app deployment`:

```text
{{#include ../output/app-consumers.txt}}
```

## A cluster that the list does not name

Here the virtual cluster `tenant-b` runs `platform-addons@1.0.0`, and the consumer list of Palette names `tenant-a` alone:

```text
{{#include ../output/group-consumers.txt}}
```

## Where a pack version runs

The profile versions `aws-stack@1.1.0` and `aws-stack@1.1.1` pin `kubernetes@1.36.2`, so each one gives its consumers:

```text
{{#include ../output/consumers-pack.txt}}
```

| Case | What strata does |
| --- | --- |
| The ref | `pack:<name>@<version>`, or `pack:<registry>/<name>@<version>` to keep the pins from one registry, by name or uid. `@latest` is an error: `strata packs <name>` lists the versions. |
| The profile versions | Strata reads each profile version of the scope for its packs, as `strata list --pack` does. A version whose document strata cannot read stays, with its error. |
| The consumers | Each version gives the answer of `strata consumers <uid>`, with the same options. |
| The exit | `1` when a version has a consumer. `0` when none has one, and each reading succeeded. `2` when none has one, and a reading failed. |

## More cases

| Case | Page |
| --- | --- |
| The other words of `NOT CHECKED`, the JSON, and a consumer in another project | [A profile of the tenant](../reference/cases/consumers.md#a-profile-of-the-tenant) |
| How strata reads the edge hosts | [Edge hosts](../reference/cases/consumers.md#edge-hosts) |
| The line of a cluster template | [Cluster templates](../reference/cases/consumers.md#cluster-templates) |
| An app profile with no consumer, the JSON, and the listing of each project | [App profiles](../reference/cases/consumers.md#app-profiles) |
| How strata finds `tenant-b` | [A cluster that the list does not name](../reference/cases/consumers.md#a-cluster-that-the-list-does-not-name) |
| `--list-only`, and the requests of each reading | [The list of Palette alone](../reference/cases/consumers.md#the-list-of-palette-alone) |
| A cluster whose version a version bump overwrote | [A cluster that runs an overwritten version](../reference/cases/consumers.md#a-cluster-that-runs-an-overwritten-version) |

## What to expect

| Exit | Meaning |
| --- | --- |
| `0` | Nothing uses the version, and each reading succeeded. The profile lists no cluster and no cluster template. The search beside the list finds no cluster that applies it, and no edge host binds it. For a profile of the tenant, strata searched each project. For an app profile: the app profile lists no app deployment, and the listing of each project finds none. |
| `1` | A cluster, an edge host, a cluster template, or an app deployment uses the version, whatever else failed. |
| `2` | Strata could not answer: it found no consumer, and a reading failed or a project was not checked. A consumer can be missing, so do not delete the version. |

| Case | What strata does |
| --- | --- |
| The ref | A profile uid, `<name>@<version>`, `<name>@latest`, a profile record, an app profile ref, or an app profile record. Strata uses the uid and the project of a record. A pack ref gives [Where a pack version runs](#where-a-pack-version-runs). A cluster, edge host, or cluster group ref, or a record of one or of a pack, is an error: `profile-ref-required`. |
| A cluster that strata cannot read | It shows `unknown` and the error. Strata counts it as a consumer, so the exit status is `1`. |
| A cluster that Palette is deleting | It stays in the list with the state `Deleting`, and the exit is `1`. After the deletion, the list drops it. See [What the cluster listing answers](../internals/palette/clusters.md#what-the-cluster-listing-answers). |
| No consumer, and a reading failed | A consumer can be missing. The first line then says `no consumer found, and a reading failed`, and the exit is `2`. The rows and the line `NOT CHECKED` name the reading. An empty consumer list alone is not "nothing uses it". |

## Options

| Option | What it does |
| --- | --- |
| `--list-only` | Reads the consumer list that Palette computes, and no other cluster. A gate before a delete runs without it: see [The list of Palette alone](../reference/cases/consumers.md#the-list-of-palette-alone). |
| `--project <uid>` or `--project-name <name>` | Reads the version in that project, in place of the configured project. `--project ''` is tenant scope. See [Environments in the projects of one tenant](../use-cases/projects.md#7-can-i-delete-this-version). |
| A record, or `project:<project>/<ref>` | Strata reads a record that names a project in that project. A ref `project:<project>/<ref>` reads the version in its own project, and has priority over the flags: see [Refs](../reference/refs.md). |
| `--format markdown` | Writes a table with the version that each cluster runs, and marks each edge host, each cluster template, and each app deployment. A second table gives the rows of `searched:`. The scope is a sentence, and `NOT CHECKED` is bold. |
| `--json` | Writes [`strata-consumers/1`](../reference/documents.md#strata-consumers1), or [`strata-pack-consumers/1`](../reference/documents.md#strata-pack-consumers1) for a pack ref. |
| `--format`, `--compact`, `--color`, `--no-color`, and `-q` (`--quiet`) | The output options that each report command takes: see [Output formats](./index.md#output-formats). |

The help of the command:

```text
{{#include ../output/help-consumers.txt}}
```
