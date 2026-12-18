# strata list

List the profile versions, clusters, projects, saved tag filters, and
registries in the scope. The first column of each line is a ref or a name that
the other commands accept. [More cases of `strata list`](../reference/cases/list.md)
gives the edge cases.

## List the refs in the project

The examples use the projects `dev` and `prod`, and here `PALETTE_PROJECT=dev`
gives the profiles and the clusters of `dev`:

```text
{{#include ../output/list.txt}}
```

## Read each row deeper

`--detail` reads each profile version for its packs and their registries, its
consumers, and whether it is published, and each cluster for its profiles:

```text
{{#include ../output/list-detail.txt}}
```

| Part of a row | What it gives |
| --- | --- |
| A pack row | The layer and the ref of the pack, with the registry that the profile version takes the pack from: see [The registry of each pack](../reference/cases/list.md#the-registry-of-each-pack). A pack under another tag name shows the tag after its ref: `(tag LTS__24.x)`. |
| The end of a version row | The number of its consumers, `draft`, and the scope: see [The consumers of a version](../reference/cases/list.md#the-consumers-of-a-version), [A version that nobody published](../reference/cases/list.md#a-version-that-nobody-published), and [A profile of the tenant](../reference/cases/list.md#a-profile-of-the-tenant). |

## List the projects

`strata list projects` names each project that the key can see:

```text
{{#include ../output/list-projects.txt}}
```

## List the registries

`strata list registries` names each registry that the key can see, with its uid
and its kind: `pack`, `helm`, or `oci`:

```text
{{#include ../output/list-registries.txt}}
```

## List another project

`--project-name prod` lists the project `prod`:

```text
{{#include ../output/list-prod.txt}}
```

## Find the clusters of a label

`--tag env=prod` keeps the clusters with the label `env=prod`, in each project that the key can read:

```text
{{#include ../output/fleet-tag.txt}}
```

| Rule | What it says |
| --- | --- |
| The labels | `--tag KEY=VALUE` keeps the clusters with that label, and `--tag KEY` the clusters that have the key. Give it again for each label: each must hold. A tag of the provider is a label: `env:prod` is `env=prod`. |
| The scope | Palette searches every project the key can read, so the listing is at tenant scope, and each row names its project and ends with the labels of the cluster. `--project` or `--project-name` keeps the search in that project: see [The search of one project](../reference/cases/list.md#the-search-of-one-project). |
| `--filter NAME` | It keeps the clusters that a saved tag filter selects, by its name or uid. |

`strata list filters` names each saved tag filter of the tenant, and what it selects:

```text
{{#include ../output/fleet-filters.txt}}
```

## Find the profiles a cluster runs

`strata consumers <name>@<version>` names the clusters that use a profile
version, and `strata list clusters --detail` names the profiles of each cluster:

```text
{{#include ../output/list-applied.txt}}
```

| Part | What it says |
| --- | --- |
| A line under a cluster | One profile the cluster applies, with its uid and its type, in the order the cluster document lists them. That order is no install order: see [The order of the profiles of a cluster](../internals/palette/clusters.md#the-order-of-the-profiles-of-a-cluster). A cluster with an add-on profile shows each one: see [A cluster does not run its release](../use-cases/cluster-release.md). |
| `behind: an update waits` | The profile has a change that the cluster has not taken: Palette says an update waits for it. See [A cluster record says whether an update waits](./snapshot/cluster.md#whether-an-update-waits). |
| A cluster that strata cannot read | It stays in the list with its error. |
| A virtual cluster or an imported cluster | See [The virtual clusters](../reference/cases/list.md#the-virtual-clusters) and [An imported cluster](../reference/cases/list.md#an-imported-cluster). |

## Ask about one cluster

`--cluster payments` keeps the clusters whose name or uid holds the text, in
upper or lower case:

```text
{{#include ../output/list-cluster.txt}}
```

## Find the profile versions that carry a pack

`--pack cilium` keeps the profile versions with a pack whose name contains the
text, in upper or lower case:

```text
{{#include ../output/list-pack.txt}}
```

## A kind that the key cannot read

Here the role of the key in `dev` gives the profiles and not the clusters:

```text
{{#include ../output/list-denied.txt}}
```

| Part | What it says |
| --- | --- |
| The answer of Palette | A role can give some reads of a project and not others. Palette answers the cluster listing with HTTP 500 and the code `ResourceAccessDenied`. |
| The output | Strata prints what it read, and one line for each kind that it could not read. The exit is `2`. When strata reads no kind, see [No kind that the key can read](../reference/cases/list.md#no-kind-that-the-key-can-read). |

## What to expect

| Subject | What to expect |
| --- | --- |
| The kinds | Name the kinds to list: `strata list profiles`, or `strata list clusters projects`. With no kind, strata lists profiles and clusters. Each kind also takes its singular, so `strata list project` lists the projects. |
| `strata list packs` | An error before any request: see [The packs of a registry](../reference/cases/list.md#the-packs-of-a-registry). |
| The order | Profiles sort by name, then by version, in the order of Semantic Versioning, so `1.9.0` comes before `1.10.0`, and `1.0.1-rc.1` before `1.0.1`. Clusters, projects, and registries sort by name. |
| The requests of `--detail` | One request for each version, two for each cluster, and one for the registry listing. `--detail` reads each cluster and its notifications. |
| The registries | `--registry` of `strata packs` and a `pack:` ref take the name or the uid of a registry: see [The registries](../reference/cases/list.md#the-registries). |

| The scope of the listing | Profiles | Clusters | Projects |
| --- | --- | --- | --- |
| A project | the profiles of the project and the profiles of the tenant | the clusters of the project | each project the key can see: strata reads the projects at tenant scope in every scope |
| Tenant scope | the profiles of the tenant only | the clusters of every project: see [The clusters of every project](../reference/cases/list.md#the-clusters-of-every-project) | each project that the key can see |

| Exit | Meaning |
| --- | --- |
| `0` | Strata read each kind. |
| `2` | Strata cannot read a kind or refuses a kind: see [A kind that the key cannot read](#a-kind-that-the-key-cannot-read). |

## Options

The help of the command:

```text
{{#include ../output/help-list.txt}}
```

| Option | What it does |
| --- | --- |
| `--detail` | See [Read each row deeper](#read-each-row-deeper). Name a kind to read that kind alone: `strata list profiles --detail`. |
| `--pack <text>` | It reads each profile version, one request for each. It also lists only profiles, unless you name the kinds. See [The match of `--pack`](../reference/cases/list.md#the-match-of---pack). |
| `--tag`, `--filter` | Keep the clusters of a label or of a saved tag filter: see [Find the clusters of a label](#find-the-clusters-of-a-label). |
| `--cluster <text>` | It reads only those clusters, and it lists clusters only, unless you name the kinds. It reads each cluster that it keeps, as `--detail` does. |
| `--project-name <name>`, `--project <uid>` | `--project-name <name>` lists another project by its name, and `--project <uid>` does the same with the uid. `--project ''` is tenant scope. |
| `--format`, `--json`, `--compact`, `--color`, `--no-color`, `-q` (`--quiet`) | The output options that each report command takes: see [Output formats](./index.md#output-formats). `--json` writes [`strata-list/1`](../reference/documents.md#strata-list1). |
