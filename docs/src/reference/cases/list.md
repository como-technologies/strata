# More cases of `strata list`

[`strata list`](../../commands/list.md) shows one example for each point. This page gives
the other cases, each with its output.

## The registries

`--registry` of [`strata packs`](../../commands/packs.md) takes the name or the uid. So
does a `pack:<registry>/<name>@<version>` ref: see [Refs](../refs.md).
A registry of the system and a registry of the tenant can have one name. Then
a ref takes the uid: see
[`registry-name-ambiguous`](../errors.md).

The JSON gives `name`, `uid`, and `kind` for each registry. A kind of a later
Palette release keeps its text:

```text
{{#include ../../output/list-registries-json.txt}}
```

Strata reads the registry listing of Palette in the scope of the listing, as
the pack rows do. When the listing answers an error, also HTTP 404, the exit
is `2`. With no other kind, `list` fails with that error. With another kind,
`errors` holds it: see
[A kind that the key cannot read](../../commands/list.md#a-kind-that-the-key-cannot-read).

## The packs of a registry

`strata list packs` is an error. It exits `2` before any request:

```text
{{#include ../../output/list-packs-refused.txt}}
```

A list of each pack of a registry is a catalog, and strata is no catalog: see
[The rules of the scope](../../boundary.md#the-rules-of-the-scope).
`strata list --detail` gives the packs that each profile version pins, and
[`strata packs <name>`](../../commands/packs.md) gives the versions of one pack.

## The clusters of every project

`--project ''` is tenant scope:

```text
{{#include ../../output/list-tenant.txt}}
```

A cluster line then ends with its project. A cluster ref works only in the
project of the cluster: set `PALETTE_PROJECT` before you use it. See
[The same names in two projects](../../use-cases/same-names.md).

## The search of one project

`--project` or `--project-name` keeps the search of `--tag` in that project:

```text
{{#include ../../output/fleet-tag-project.txt}}
```

A key with a role in one project needs it, such as the key of [a set of
clusters](../../automation/observer-clusters.md). At tenant scope, Palette refuses the
search to a key with no `project.list` in the tenant, with HTTP 403 and
`AccessDenied`. The saved tag filters of `--filter` need `filter.list` and
`filter.get` in the tenant. A live run shows these refusals to a key with
Project Viewer alone. See [The reach of a
search](../../internals/palette/clusters.md#the-reach-of-a-search).

## The search and the cluster listing

`--tag` and `--filter` always search at tenant scope, and list clusters alone.
Each listed cluster carries its labels in the JSON.

Strata reads the search schema of the tenant first. When the search takes no
`tags`, or Palette has no search, strata reads the cluster listing and matches
the labels itself, with the same rules, and the heading says so. The search
lists no virtual cluster unless a condition asks for it: see
[The virtual clusters](#the-virtual-clusters). `strata snapshot filter:NAME
--dir DIR` writes a record of each cluster: see
[Find the fleet from Palette](../../use-cases/fleet.md).

## The virtual clusters

The cluster listing of Palette omits each virtual cluster. Its search
omits them too, unless a condition asks for the environment `nested`, the
cloud type of a virtual cluster. So strata asks the search for them, in the
scope of the listing. A list of clusters holds the virtual clusters of the
scope, from the search of Palette. That is one request for the schema of the
search, and one for the search.

The row of a virtual cluster ends with its cluster group:

```text
{{#include ../../output/group-list.txt}}
```

The JSON gives `virtual` on each virtual cluster: its cluster group, and the
cluster that hosts it. `includesVirtual` says that strata asked for them:

```text
{{#include ../../output/group-list-json.txt}}
```

`--tag` and `--filter` send the search a second time, with the same condition
added. So a virtual cluster that carries the label is in the answer:

```text
{{#include ../../output/group-list-tag.txt}}
```

`cluster:<name>` of a virtual cluster resolves through the same search:

```text
{{#include ../../output/group-member-by-name.txt}}
```

With `--format markdown`, the column `virtual` names the group. When Palette
has no search, or its search takes no `environment`, the list holds no virtual
cluster, and the heading says so. `consumers` names a virtual cluster from the
consumer list of Palette and from the same search: see
[Cluster groups](../../internals/palette/other-objects.md#cluster-groups).

## The profiles of a cluster

With `--format markdown`, the `behind` column of `strata list clusters --detail`
says `yes` and names the profiles, `no`, or `-` when Palette did not say. See
[Find the profiles a cluster runs](../../commands/list.md#find-the-profiles-a-cluster-runs).

Read the uid when you need the identity. A published version can be updated
after its publish, and then one `<name>@<version>` means two contents at two
times. A legacy version bump can overwrite a uid, and then one uid names two
versions.

## One cluster in two projects

`--cluster` reads each cluster that it keeps, as `--detail` does. `--pack`
reads each version in the same way. A person who names one cluster asks what
that cluster runs.

At tenant scope the text can match a cluster in more than one project, and each
one is an answer:

```text
{{#include ../../output/list-cluster-tenant.txt}}
```

The two clusters have one name. A name is not an identity: two clusters with
one name can also run one version and different content. See
[The same names in two projects](../../use-cases/same-names.md).

## An imported cluster

Palette builds a cluster from a cluster profile. A person can also import a
cluster that runs elsewhere. An imported cluster runs add-on profiles alone,
and in read-only mode it runs none.

With `--detail`, the row of an imported cluster with no profile says why:

```text
{{#include ../../output/list-imported.txt}}
```

With `--format markdown`, the `profiles` cell of the row holds the note. The
JSON gives `clusterType` on each cluster, as Palette lists it. `PureManage` is
a cluster that Palette built. `AlloyMonitor`, `AlloyAssist`, and `AlloyExtend`
are clusters that a person imported:

```text
{{#include ../../output/list-imported-json.txt}}
```

The listing gives no import mode. The console of Palette shows it, `read-only`
or `full`, and strata does not read it. See
[An imported cluster](../../internals/palette/clusters.md#an-imported-cluster).

## The match of `--pack`

A pack is not a ref. In a terminal, the part of each pack name that matched is
marked, as a search tool marks a match. A pipe, a file and `--no-color` get the
plain name.

`--detail` reads the same packs with no filter, so every profile version shows
what it carries: see
[Read each row deeper](../../commands/list.md#read-each-row-deeper). A version
that strata cannot read stays in the list with its error, because strata
cannot tell if it carries the pack.

[Find the profiles that carry a pack](../../use-cases/find-a-pack.md) searches
every project.

## The registry of each pack

Each pack row gives the layer and the ref of the pack:
`pack:<registry>/<name>@<version>`, with the registry that the profile version
takes the pack from. The ref is in single quotes when it holds a space, so a
copy pastes back into a shell. Two registries can have the same pack version,
and a profile pins one of them.

Here `aws-stack@1.1.18` takes `csi-aws-ebs` 1.65.0 from `Palette Registry`, and
`aws-stack@1.1.1` takes it from `Public Repo`:

```text
{{#include ../../output/pack-which-registry.txt}}
```

The pack ref of a profile names its registry by the uid alone. So strata reads
the names from the registry listing of Palette, with one more request for the
command. A registry that the key cannot see shows its uid. A registry whose
name holds a `/` shows its uid too, because a `pack:` ref cannot take that
name. See [Refs](../refs.md). No `pack:` ref reads a pack with no
registry, such as a manifest pack, so its row reads
`pack <name> <version> (no registry)`. The JSON gives `registryUid` and
`registry` on each pack. With `--format markdown`, the pack ends with `in` and
the registry. See [The kind of each thing](../formats.md#the-kind-of-each-thing).

When the registry listing answers HTTP 404 or 405, strata reads it as no
listing, and each pack row shows the uid. Each other error, such as HTTP 403,
is an error of the profiles, and the exit is `2`: see
[A kind that the key cannot read](../../commands/list.md#a-kind-that-the-key-cannot-read).

## A version that nobody published

A version that nobody published has its packs in its draft. `--detail` and
`--pack` read the packs of the draft, and the row of the version ends with
`draft`:

```text
{{#include ../../output/list-draft.txt}}
```

The JSON gives `published` for each version that strata read:

```text
{{#include ../../output/list-draft-json.txt}}
```

With `--format markdown`, the ref cell of the version ends with `draft`. A
published version with a draft that waits shows its published packs, with no
mark. A record of a version that nobody published holds content that a person
can change before the publish. A live run shows the row, the JSON, and the
published version with a draft that waits: see
[draft.sh](../../development/live-runs.md#draftsh). See also
[Drafts](../../internals/palette/profiles.md#drafts).

## The consumers of a version

With `--detail`, the row of a version ends with the number of its consumers.
Strata counts what the profile document names: the clusters of its consumer
list, and the cluster templates that link the version. Palette refuses the
delete of the version while one of them uses it.

Here the template `aws-standard` links `aws-stack@1.0.0`, which no cluster runs:

```text
{{#include ../../output/list-consumers.txt}}
```

`--json` gives the number in `consumers`, and the count of each kind in
`consumersByKind`:

```text
{{#include ../../output/list-consumers-json.txt}}
```

`strata consumers --list-only` reads the same document, so it names the same
consumers. It also searches the edge hosts:

```text
{{#include ../../output/list-consumers-same.txt}}
```

`list profiles --detail` costs one request for each version, and one request
for the registry listing. It reads no edge host, and
it does no second reading. So an edge host that the version is bound to, and a
cluster that the list of Palette omits, are not in the count.
`strata consumers` finds them: see [Edge hosts](../../commands/consumers.md#edge-hosts) and
[A cluster that the list does not name](../../commands/consumers.md#a-cluster-that-the-list-does-not-name).

## A profile of the tenant

A tenant administrator publishes a profile at tenant scope. Palette lists it
in each project, beside the profiles of the project. So a tenant profile and a
project profile can have one name and one version:

```text
{{#include ../../output/scope-list.txt}}
```

The row of a version whose scope is not the scope of the listing ends with its
scope, here `tenant`. The two rows differ in the uid. The JSON gives `scope`
for each version: `project`, `tenant`, or `system`:

```text
{{#include ../../output/scope-list-json.txt}}
```

Strata reads the scope from the profile search of Palette. It sends one request
for the tenant versions and one for the system versions, with 50 profile names
on a page. With `--detail` or `--pack`, it reads the scope in the document of each
version, and sends no search. When Palette has no profile search, the JSON has
no `scope`, and no row has the mark. See
[The scope of a version](../../internals/palette/profiles.md#the-scope-of-a-version).

A `<name>@<version>` that two scopes answer is an error. `snapshot`, and each
other command that takes the ref, exits `2` with `profile-name-ambiguous`. The
error names each uid with its scope:

```text
{{#include ../../output/scope-ambiguous.txt}}
```

Give the uid in place of the name:

```text
{{#include ../../output/scope-by-uid.txt}}
```

With `--detail`, the mark ends the row after the consumers. A tenant version
that nobody published shows both marks: `tenant, draft`.

```text
{{#include ../../output/scope-packs.txt}}
```

At tenant scope, `--project ''`, the listing holds the profiles of the tenant,
and no row has the mark:

```text
{{#include ../../output/scope-tenant.txt}}
```

## No kind that the key can read

`--json` gives the error of each kind that strata could not read in `errors`,
under the name of the kind. With `--format markdown`, the line follows the
tables. See
[A kind that the key cannot read](../../commands/list.md#a-kind-that-the-key-cannot-read).

When strata reads no kind of the command, the command fails with the error of
the first kind. Here no role of the user gives the saved tag filters:

```text
{{#include ../../output/list-denied-filters.txt}}
```

The message names what Palette denied, here the permission `filter.list`. The
lookup of `dev` got an answer first, so the key is right, and the message does
not name the key. Strata sends no denial again: see
[Refusals that strata does not send again](../errors.md#refusals-that-strata-does-not-send-again).
[The role that a key needs](../../internals/palette/clusters.md#the-role-that-a-key-needs)
gives the permissions of each read.
