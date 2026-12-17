# More cases of `strata consumers`

[`strata consumers`](../../commands/consumers.md) shows one example for each point. This page gives
the other cases, each with its output.

## What strata searched

| Row | What strata read | What the row gives |
| --- | --- | --- |
| Each row of the block `searched:` | One reading. | What the reading found: counts, and no name of a cluster. So no row reads as a consumer: each consumer is a line above the block. |
| `consumer list` | The consumer list that Palette computes for the version. | The clusters and the cluster templates that the list names. |
| `cluster search` | The cluster search, with the name of the profile. | The other clusters that the search names: how many run this version, how many run other versions, and how many strata could not read. |
| `cluster listing` | Each cluster of the cluster listing, in place of the search when the search of Palette takes no `clusterProfiles`. | The other clusters of the listing, and how many run this version. |
| `cluster groups` | The cluster groups that pin the version, and their virtual clusters. | The groups, their other virtual clusters, and how many run this version. |
| `edge hosts` | The edge host search, and the edge host search of the project of a profile of a project. | `none found` when the search names no edge host, or how many of its edge hosts are bound to the version. |
| `app deployments` | For an app profile, the app deployment listing of each project that can use the version. | The app deployments of the listing that run the version, and that the consumer list does not name. |
| A row that says `not done` or `not read` | | The reason. |
| The line `scope:`, after the block | The scope of the profile. | See [A profile of the tenant](../../commands/consumers.md#a-profile-of-the-tenant). |

## How strata finds each consumer

- The names and the projects come from `status.inUseClusters` of the profile.
  Strata then reads each cluster in its own project, for its state and the
  version that its copy names.
- Palette computes `status.inUseClusters` when it is asked, in the projects the
  key can read. It gives an empty list on an error too. So strata also asks the
  cluster search for the clusters that run a version of the profile by its name.
  The search goes to the scope of the profile, and asks for the virtual clusters
  too.
- Strata then lists the cluster groups of the tenant and of the scope of the
  key. It keeps each group that pins the version, because the search does not
  name a virtual cluster that runs the version through its group. It reads each
  cluster that the search or such a group names and the list does not. A
  cluster that applies the version and is not in the list joins the answer,
  marked `not in the consumer list of the profile`.
- When Palette has no search, or its search takes no `clusterProfiles`, strata
  reads each cluster of the cluster listing for the profiles it applies. The
  listing names no virtual cluster.
- Strata then searches the edge hosts, at tenant scope, and at the scope of
  the key when it cannot read the tenant. For a profile of a project, it also
  searches the edge hosts of that project. The search at tenant scope omits a
  project where the key cannot list them. An edge host that the version is
  bound to joins the answer with `kind: edgehost`. A Palette without the search
  has no edge hosts.
- The cluster templates come from `status.inUseClusterTemplates` of the
  profile, in every project, also the projects that the key cannot read. Each
  one joins the answer with `kind: template`, its uid, name, and project, and no
  state and no version.
- When strata finds no consumer, and a reading failed, a consumer can be
  missing. The reading that failed can be the search, the listing, or a cluster
  group. It can also be a cluster that one of them names, the edge host search,
  a search of a project, or an app deployment listing.
- For an app profile, the names and the projects come from
  `status.inUseApps` of the app profile. Strata then reads each app deployment
  in its own project, for its state and the version that its copy names. An app
  deployment that strata cannot read shows `unknown` and the error, and counts.
  Strata also lists the app deployments of each project that can use the
  version. A project that refuses the listing is in the line `NOT CHECKED`.
  No edge host binds an app profile, so strata reads no edge host.

## A profile of the tenant

[A profile of the tenant](../../commands/consumers.md#a-profile-of-the-tenant)
shows the line `NOT CHECKED` for a project that the key cannot search. The line
can also give three other cases:

- `each project that this key cannot list`: Palette refused the search at tenant
  scope. Then the key has no `project.list` in the tenant, and Palette lists only
  the projects of its roles.
- Each project of the listing, with `the cluster search failed`: the search at
  tenant scope failed with an error that is not a denial. The row
  `cluster search` gives the error, such as HTTP 500. Strata searched no project, so the line
  `scope:` gives `0 of 3 projects searched`.
- `each project of the tenant`, with the error: strata could not read the
  project listing, so it searched no project one by one. The line `scope:` then
  gives no count.

`--json` gives the counts in `projectsRead`.

`unread` names each project that strata could not search, with `denied` and the error:

```text
{{#include ../../output/retire-tenant-json.txt}}
```

When a cluster of `prod` runs the version, the consumer list names it.

The row names its project by the name, also when the key reads the profile in `dev`:

```text
{{#include ../../output/retire-tenant-in-use.txt}}
```

Exit `1`: a consumer decides the exit, also when a project is not checked.

`--list-only` searches no project one by one. See
[The reach of a search](../../internals/palette/clusters.md#the-reach-of-a-search).

## Edge hosts

A profile bound to an edge host is a consumer too. The consumer list of a
profile names clusters only, so strata reads each edge host the key can list:
see [Edge hosts](../../commands/consumers.md#edge-hosts). See
[A profile runs on edge hosts](../../use-cases/edge-hosts.md).

## Cluster templates

In `dev`, the template `aws-standard` links `aws-stack@1.1.1`: see
[Cluster templates](../../commands/consumers.md#cluster-templates). The exit is
`1`.

No ref of strata reads a cluster template, so a template line starts
with its uid and ends with `cluster template`. The row `consumer list` counts
it. A template has no state, and it keeps no copy of the
version. The profile document names each template, so a template costs no
request.

## App profiles

The consumers of an app profile version are its app deployments. Give the app
profile as `appprofile:<name>@<version>`, `appprofile:<name>@latest`,
`appprofile:<uid>`, or a record of an app profile.

When no app deployment uses the version, the exit is `0`:

```text
{{#include ../../output/app-consumers-free.txt}}
```

When an app deployment uses it, the exit is `1`: see
[App profiles](../../commands/consumers.md#app-profiles). Palette refuses the
delete of an app profile while an app deployment uses it. An app deployment
line starts with its uid and ends with `app deployment`. The state is the state
of the deployment, for example `Deployed`.

In `--json`, the kind of the consumer is `app`:

```text
{{#include ../../output/app-consumers-json.txt}}
```

The line `scope:` gives the scope of the app profile. Only the app deployments
of its project can use an app profile of a project. Palette names them in the
consumer list only when a role of the key gives `cluster.get` in that project.
So strata also lists the app deployments of the project, and keeps each one
that runs the version. The row `app deployments` counts the ones that the
consumer list does not name.

Here the consumer list of the key is empty, and the exit is `1`:

```text
{{#include ../../output/app-consumers-unlisted.txt}}
```

When Palette refuses the listing, the line `NOT CHECKED` names the project, and the exit is `2`:

```text
{{#include ../../output/app-consumers-not-checked.txt}}
```

Each project of the tenant can use an app profile of the tenant or of the
system. So for such an app profile, strata lists the app deployments of each
project of the tenant listing. The line `scope:` then counts the projects, and
`NOT CHECKED` names each one that refuses the listing, as for
[a profile of the tenant](../../commands/consumers.md#a-profile-of-the-tenant).

The listing of the app deployments goes to each project. So strata also sends
one page of the cluster search at tenant scope. When Palette refuses it,
`NOT CHECKED` names each project that this key cannot list. When the search
fails in another way, strata lists no project, and the row `app deployments`
gives the error. No edge host binds an app profile. See
[App profiles](../../internals/palette/other-objects.md#app-profiles) and
[An app profile is updated in place](../../use-cases/app-profiles.md#5-find-the-app-deployments-before-a-delete).

## A cluster that the list does not name

[A cluster that the list does not name](../../commands/consumers.md#a-cluster-that-the-list-does-not-name)
shows the virtual cluster `tenant-b`, which the consumer list omits. The row
`consumer list` counts `tenant-a` alone. Beside the list,
strata asks the cluster search of Palette for the clusters that run the profile. It sends one search with `clusterProfiles` equal
to the name of the profile. When the search takes `environment`, it sends a
second one that also has the environment `nested`, as `list clusters` does. The
search takes a name, and not a uid, so it names the
clusters that run any version of the profile.

The search goes to the scope of the profile: its project, or the tenant for a
profile of the tenant. The search names no virtual cluster unless a condition
asks for it. Strata then reads each cluster that the search names and
the list does not. It keeps the clusters whose copy is the version, with the
state and the version of each. The cluster listing names no virtual cluster, so
a reading of the listing cannot find `tenant-b`.

The search does not name a virtual cluster that runs the version through its
cluster group either: here `tenant-b` runs `platform-addons` because `dev-group`
pins it. So strata also lists the cluster groups and keeps each group that pins
the version. Then it reads each of the virtual clusters of those groups that the
list and the search do not name. That is how strata finds `tenant-b`, and the
row `cluster groups` counts it. See
[What the cluster listing answers](../../internals/palette/clusters.md#what-the-cluster-listing-answers).

## The list of Palette alone

`--list-only` reads the consumer list that Palette computes, and no other
cluster. It costs one request for each consumer.

The search beside the list costs these requests:

- One for each 50 clusters that the search names.
- One for each cluster that the list does not name.
- Two for the listings of the cluster groups.
- One for each cluster group.
- One for each 50 virtual clusters of a group that pins the version.
- For a profile of the tenant or of the system, one for the project listing.
  Then each project gets one search of the clusters and one of the edge hosts.
  When the search takes `environment`, each project gets one more search for
  the virtual clusters.
- For a profile of a project, one for each 50 edge hosts of its project.
- For an app profile, one for each 50 app deployments of each project that can
  use the version. For an app profile of the tenant or of the system, one more
  for the project listing, and one for the cluster search.

When the search of Palette takes no `clusterProfiles`, the listing costs one
request for each cluster of the fleet.

With `--list-only`, the rows of the search and of the groups say `not done` and `not read`:

```text
{{#include ../../output/consumers-list-only.txt}}
```

A consumer that the list does not name is then not found, and the list is
empty when the read fails. An empty list exits `0` with `--list-only`: no
reading failed, because strata did none. So a gate before a delete runs without
`--list-only`.
The edge hosts are read with it too: the consumer list names clusters alone.
The cluster templates are in it too: the profile document names them.
`strata list --detail` counts the same clusters and templates for each version
of the scope: see
[The consumers of a version](../../commands/list.md#the-consumers-of-a-version).

## A cluster that runs an overwritten version

In another project, a version bump overwrote the version that `payments` runs:

```text
{{#include ../../output/overwritten-consumers.txt}}
```

The copy of the cluster names `1.1.1`, but the uid names `1.2.0` now. A legacy
version bump or a rename overwrote the version that the cluster runs. See
[A version bump overwrites a version](../../use-cases/overwritten.md).
