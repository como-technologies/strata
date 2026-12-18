# More cases of `strata compare`

[`strata compare`](../../commands/compare.md) shows one example for each point. This page gives
the other cases, each with its output.

## `strata compare`

### Two sides in two projects

`--project` and `--project-name` read each side that is not a record file in
that project, in place of the configured project. `--project ''` is tenant
scope. `--project-a` and `--project-name-a` read side A, the first ref, in that
project, and `--project-b` and `--project-name-b` read side B, the second ref.
The flag of a side has priority over `--project`.

The line `project` follows `root` when the two sides are in two projects. It
names the project of each side by uid, or `tenant scope` for a side with no
project.

`--project-a` and `--project-b`, or their names, read each side in its own project:

```text
{{#include ../../output/projects-compare.txt}}
```

`a.projectUid` and `b.projectUid` of the JSON name the same projects. See
[Environments in the projects of one tenant](../../use-cases/projects.md).

A ref can also name its project, as `project:prod/cluster:payments`. The
project is a uid or a name, and it has priority over each flag. See
[Refs](../refs.md).

### Notes in the report

A `note` line follows `root` in these cases:

| Note | Cause | Page |
| --- | --- | --- |
| `the roots differ only by the tag name a pack is pinned under` | One pack build under two tag names. The result is `SAME CONTENT`. | [One pack build under two tag names](../../use-cases/tag-name.md) |
| `the roots differ only by the packUid that Palette mints` | One manifest in two profiles. The result is `SAME CONTENT`. The pack line shows `IDENTITY` and no impact. | [One manifest in two profiles](../../use-cases/manifest-pack.md) |
| `both sides are <name>@<version> (uid <uid>): the version was edited in place` | One uid and one version, with two roots. | [A published version is edited in place](../../use-cases/edited-in-place.md) |
| `<ref>@draft is the draft of <name>@<version> (uid <uid>): its publish makes this change` | One side is the draft of the version on the other side, and the roots differ. | [Review a draft before its publish](../../use-cases/draft.md) |
| `the content uses macro <m>: the root covers its name and not its value, so an edit of a macro does not show` | The values or the manifests of either side name a user macro. | [Macros](../../commands/snapshot/cluster.md#macros) |
| `macro <m> has another value on each side: ...` | Two records with the digests of their macro values, and a macro that differs. `compare` exits `1`, also when the roots are equal. | [Macros](../../commands/snapshot/cluster.md#macros) |
| `pack <key> names image <a> on one side and <b> on the other: the root does not cover the annotations` | A pack names its machine image in `imageId` on both sides, and the two differ. `compare` exits `1`, also when the roots are equal. | [The OS pack names a new machine image](../../use-cases/os-image.md) |
| `INVALID on side B: <reason>`, on the line of a pack | Palette marks the pack invalid on that side: the registry deleted its tag. `side A`, `side B`, or `both sides`. `summary.packsInvalid` counts these packs. The exit code does not change. | [A registry deletes the tag of a pack](../../use-cases/invalid-pack.md) |
| `pack <key> has no upstream digest: Palette gives none, so a change of the archive does not show` | A pack from a registry with `upstreamSource: none`, on either side. A line under the pack says it too. | [The content digest](../../internals/hashes.md#the-content-digest) |
| `pack <key> has a masked value at <path>: an equal root does not show an equal secret` | A pack whose values, or the content of one of its manifests, hold `********` on either side. A line `masked: <path>` under the pack says it too. `packs[].masked` in the JSON gives each path. | [A secret changes in a pack value](../../use-cases/masked-value.md) |
| `the impact table says repave, and Palette says no repave for this cluster: the table does not describe its upgrade engine` | `--repave`: the level is `repave`, and Palette says no repave. | [Ask Palette if the change repaves](../../commands/compare/repave.md) |
| `Palette says repave for this cluster, and the impact table says <level>, with no OS or Kubernetes change that repaves. ...` | `--repave`: Palette says repave, and the level is below `may-repave`. | [A key from a variable](#a-key-from-a-variable) |
| `cluster <c> is behind: Palette says an update of <profile> waits for it, since <time>` | A cluster side whose record says that an update waits. The copy is not the profile. | [Whether an update waits](../../commands/snapshot/cluster.md#whether-an-update-waits) |
| `a repave of cluster <c> waits for approval, since <time>: <code> <pack> (<keys>). Palette refuses an update of its profiles until a person approves it` | A cluster side whose record says that a repave waits. | [Whether a repave waits](../../commands/snapshot/cluster.md#whether-a-repave-waits) |
| `cluster <c> runs <pack> <version>, and its profile declares <version>` | A cluster side whose `running` tier holds another version of a pack than its profile. | [Two clusters on one release differ](../../use-cases/cluster-tiers.md) |
| `uid <uid> is <name>@<a> on one side and <name>@<b> on the other` | One uid under two versions. Strata prints one note for each such uid, also under `IDENTICAL`. `verify` omits it when its verdict already names the overwrite. | [A version bump overwrites a version](../../use-cases/overwritten.md) |
| `the move adds the required variable <name> with no default value: ...` | Side B adds a required variable with no default value. Two versions of one profile, or `--validate`. | [The checks of a move](../../commands/compare/versions.md#the-checks-of-a-move) |
| `<pack> <from> -> <to> skips a minor version: ...` | The pack of the `k8s` layer moves more than one minor version, or to a higher major version. Two versions of one profile, or `--validate`. | [The checks of a move](../../commands/compare/versions.md#the-checks-of-a-move) |
| `side A is a pack version, so side B and its root hold only the pack <name> and the variables that its values use. ...` | One side is a pack version of a registry, and the other side is not. The report gives no impact, and the exit follows the layer of the pack. | [Compare a pack version with its layer in a profile](../../use-cases/pack-versions.md#5-compare-a-pack-version-with-its-layer-in-a-profile) |

The report prints each note one time. Two records of one cluster can give the
same note on each side. An example is the note of a pack at another version
than its profile. `verify` also prints each note one time.

When a pack build has a new tag name and a manifest pack has a new uid, one note
names both. When either side is a cluster, the edit note adds `or changed on a
cluster`: a person can edit the pack values on a cluster.

One more note comes after the pack lines, not after `root`. The line
`note: pack order changed between the two profiles` says that the two sides
list their packs in another order. The order is content, whether or not a pack
changed:
[What Palette does](../../internals/palette/clusters.md#the-order-of-the-profiles-of-a-cluster).
The markdown report writes the same line as a quotation.

## Two versions

[Two versions](../../commands/compare/versions.md) shows the report and its
impact.

### A diff without comments

`--no-comments` with `--full` omits each line that is only a comment or only
blanks, on each side. The values of a pack often hold more lines of comments
than values. Here the values of `aws-stack@1.1.2` change one value of the pack
`csi-aws-ebs` that the registry gives.

The diff of `--full` holds three lines of comments:

```text
{{#include ../../output/pack-layer-full-diff.txt}}
```

With `--no-comments`, each line of the diff is a value:

```text
{{#include ../../output/pack-layer-no-comments-diff.txt}}
```

The option reads each line as text, also a line in a block of text such as a
script. The numbers in each `@@` line count the lines that the diff keeps.

### The field unified of a pack

With `--json`, `--full` puts the same text in the field `unified`. It is one
string. Without `--full`, the document has no `unified`. A pack with changed
values has `values.unified`.

This filter cuts the string to its first four lines:

```text
{{#include ../../output/compare-full-json.txt}}
```

Each entry of `manifests[]` has `unified` too. This output shows a whole
string.

The manifest is the one of [One manifest in two profiles](../../use-cases/manifest-pack.md):

```text
{{#include ../../output/manifest-full-json.txt}}
```

An added manifest or a removed manifest has its text against an empty side.
Each text of the diff ends with a line break. So when only one side ends with a
line break, the diff does not show the last line as removed and added again.
[The field unified](../documents.md#the-field-unified) says what else the text
holds.

### The images in the JSON and in a path

The values of a pack declare the images that it pulls, `pack.content.images`,
and an add-on pack the Helm charts, `pack.content.charts`. When one of those
lists changes, the pack shows `IMAGES` or `CHARTS` beside `AUTHORED`. A line
names each image or chart that moved, and an `images` line under `root` counts
them across the packs.

Between two profile versions, `--json` counts them in `summary`, and flags each pack:

```text
{{#include ../../output/compare-images-count.txt}}
```

Palette mirrors the images of a pack version under a path that holds the
version, such as `…/packs/csi-aws-ebs/1.65.0/aws-ebs-csi-driver`. Strata reads a
path segment that is the version of the pack as `<version>`. So one image keeps
one repository across versions, and a version bump shows each image as
retagged:
`~ image …/csi-aws-ebs/<version>/aws-ebs-csi-driver: v1.63.1 -> v1.65.0`.

The list holds the text that the pack names. An image pushed again under one
tag does not show: see
[A vendor rebuilds an image under one tag](../../use-cases/image-tag.md).

### The checks of a move in the JSON

[The checks of a move](../../commands/compare/versions.md#the-checks-of-a-move)
reads two versions of one profile. They have one name and two versions, and
each side names its uid. So a published version and its record count, and a
candidate does not, because it has no uid yet. For a cluster side, use
`--validate`: it checks the move from the cluster to the profile version, and
asks Palette about the packs.

`--json` gives the checks in `updateChecks`:

```text
{{#include ../../output/compare-profile-checks-json.txt}}
```

## Two clusters

[Two clusters](../../commands/compare/clusters.md) shows each kind of cluster
side. A cluster can run many profiles, such as a cluster profile and the add-on
profiles of each team.

### The tiers in the JSON

A tier difference does not change `same`, and does not change the exit: the
root says whether the release is the same. `--json` carries each tier as
`clusterTiers`, and a pack whose reconciled version differs from its profile as
`runningBehind`. See
[More of the cluster than its release](../../commands/snapshot/cluster.md#more-of-the-cluster-than-its-release).

### The update that waits

[What a waiting update changes](../../commands/snapshot/cluster.md#what-a-waiting-update-changes)
gives the record of `cluster:<cluster>@pending`. Add `--repave` to ask Palette
whether the cluster repaves when it takes the update: see
[Ask about the update that waits](../../commands/compare/repave.md#ask-about-the-update-that-waits).

### The ref of a profile version and a cluster

One side can be one version of a cluster profile, and the other a `cluster:`
ref that selects no profile. Then the cluster side holds only the profile that
the version replaces. The question is whether the cluster runs the version, and
not what else it runs. In
[Compare a profile version with a cluster](../../commands/compare/clusters.md#compare-a-profile-version-with-a-cluster),
the exit is `0`: the cluster runs the release.

The comparison reads `cluster:payments` as `cluster:payments/aws-stack`, and `--json` names that ref in `source.ref` of the cluster side, here `b.ref`:

```text
{{#include ../../output/cluster-many-profiles.txt}}
```

### The move that the two questions send

`--repave` and `--validate` send the move of a profile version and a cluster to
Palette. So the report and the answer of Palette are about the same profile.

The other profiles give no `ADDED` and no `REMOVED` line:

```text
{{#include ../../output/cluster-move-asks.txt}}
```

The `note` line names a required variable that the move adds, and Palette
checks it at the update. A `note` line also names a move of Kubernetes that
skips a minor version. No validate route checks the minor step. Palette refuses
the move at the update. It also refuses it at the `PUT` of a draft and at the
publish, for a profile version that a cluster runs. See
[The checks of an update](../../internals/palette/profiles.md#the-checks-of-an-update)
and [What the route does not check](../../commands/compare/validate.md#what-the-route-does-not-check).

To compare each profile of a cluster, compare two records of the cluster. See
[A cluster does not run its release](../../use-cases/cluster-release.md).

### The profiles of a side with many profiles

The record of a side with two or more profiles joins their names and their
versions with `+`, and a reader cannot pair them. In
[A side with many profiles](../../commands/compare/clusters.md#a-side-with-many-profiles),
strata records each profile of `payments`, compares the record with the
cluster now, and verifies the record.

The verdict of `verify` gives the count too, and so does
[a row of `verify --summary`](../../commands/verify.md#check-many-records).
`strata list clusters --detail` names each profile and its version. `--json`
gives them in `a.cluster.profiles` and `b.cluster.profiles`.

### The tiers of a cluster group

Beside a cluster group, a `cluster:` ref that selects no profile holds only the
profiles that the group pins. The
question is whether the member runs the pin, and not what else it runs. A
`cluster:<cluster>/<profile>` ref keeps its own selection. See
[A cluster group pins a profile](../../use-cases/cluster-groups.md).

The tiers of a group hold what the group gives its virtual clusters, so
`compare` of a group with a member compares no tier. Two records of one group
compare their `policy` tiers: see
[The config that a cluster group gives](../../commands/snapshot/other-objects.md#the-config-that-a-cluster-group-gives).

## Ask Palette if the change repaves

[Ask Palette if the change repaves](../../commands/compare/repave.md) shows a
move, a disagreement, the update that waits, and a cluster template.

### A change that does not repave

The key `kubeadmconfig.postKubeadmCommands` is on the list of Palette, and a
change of a key that is not on it repaves nothing.

A change of the CSI values does not repave:

```text
{{#include ../../output/repave-csi-lines.txt}}
```

### The answer of `--repave` in the JSON

`--json` carries the answer as `paletteRepave`, with `required`, each reason, and `agrees`:

```text
{{#include ../../output/repave-kubeadm-json.txt}}
```

### The table and the clouds of the live runs

AWS and GCP, the two clouds that the runs used, have one upgrade engine. One
live run on AWS moved the OS pack to another registry, at one version and with
the same values. Palette said no repave, and the cluster kept its nodes. The
table takes that result: a new pack reference at one version does not repave.
See
[A pack that moves between registries](../../internals/palette/packs.md#a-pack-that-moves-between-registries).

### The body of a move

Palette resolves each profile variable before it compares the values. A
profile that the cluster runs gets the values of the cluster. A profile that the
cluster does not run gets the default of each variable. So for a move to another
version, the request names the profile that the version replaces:

- The entry has the uid of the profile that the cluster runs, and the uid of the
  version in `replaceWithProfile`.
- `packValues` holds each pack of the version, with its values as the record
  holds them. Strata resolves no variable and no macro.
- Each other profile of the cluster has its uid alone.

Palette then gives the values of the cluster to the variables of the two sides.
So a version with the OS and Kubernetes text of the cluster gets no repave, also
when its Kubernetes values read a variable.

Palette takes a pack with another tag from the profile that the cluster runs,
and not from the version. A version can move a pack of the OS or Kubernetes
layer to another version or another name. Then the request names the version
by its uid, in place of the profile that it replaces. Palette compares
the versions of the packs first, so the new version repaves. See
[what Palette builds from the request](../../internals/palette/validate-routes.md#post-v1spectroclustersuidvalidaterepave).

For a version that the cluster runs, the request names the uid of the version,
with the pack values of the version.

### The body of an update that waits

The update is an edit in place, so each profile keeps its uid. For each profile
that the update changes, strata sends each pack of the update by name, with its
values. It also sends each pack that is new to the cluster. Palette removes a
pack of such a profile when the request does not name it. For each other
profile, strata sends only the uid. See
[what Palette builds from the request](../../internals/palette/validate-routes.md#post-v1spectroclustersuidvalidaterepave).

### A record of the update that is older than the cluster

When the record of the update holds a profile that the cluster does not run
now, the record is older than the cluster. The command is correct, so the error
is `stale-record` and not `usage`. Strata stops before the `POST`.

Record the update again:

```text
{{#include ../../output/edited-stale-record.txt}}
```

### A key from a variable

A key of the answer can come from a profile variable, `{{.spectro.var.NAME}}`,
in the values of the version. The report then marks the key `from a variable`,
and `--json` gives it in `variableKeys`.

Here the version adds a kubeadm command that reads the variable `kubelet_mode`, and the cluster has no value for it:

```text
{{#include ../../output/repave-variable-lines.txt}}
```

```text
{{#include ../../output/repave-variable-json.txt}}
```

The value that the variable gets on the cluster decides that key. See
[A variable in a field that repaves](../../internals/palette/profiles.md#a-variable-in-a-field-that-repaves).

When Palette says repave and the level is below `may-repave`, the table finds no
OS or Kubernetes change that repaves. One note then names the two answers. The
route of a cluster template takes each profile by its uid, so each variable of
the version gets its default there.

Here the version changes a CSI value:

```text
{{#include ../../output/repave-template-note-lines.txt}}
```

### A version that a cluster in a template runs

`--json` names the template in `clusterTemplate`:

```text
{{#include ../../output/repave-template-json.txt}}
```

The route of the template takes no pack values. For a version that the cluster
runs now, Palette compares the copy of the cluster with itself, and the answer
says nothing.

So strata stops before the `POST` with the error `cluster-template-governs`:

```text
{{#include ../../output/repave-template-governs.txt}}
```

The same applies to an update that waits and changes a profile: the update
keeps the uid of each profile. When the update changes nothing, strata asks
the route of the template, and Palette says no repave.

### The console address of a pack of virtual machines

A record holds `********` in place of the console address of such a pack: see
[The console address of a pack of virtual machines](../../internals/palette/profiles.md#the-console-address-of-a-pack-of-virtual-machines).
Palette saves the value of the body as the address, also when the value is the
mask. So the question sends the values of the pack with the address that the
cluster holds in place of the mask. When the record holds the values of the
cluster, the question sends those values. When the cluster does not run the
pack, the question sends an empty address. Palette then makes the address from
the `serviceType` of the pack, as for a pack with no address.

Strata sends a profile that the change does not touch by its uid alone. The
route of a cluster template takes each profile by its uid alone too. So for a
cluster with one of these packs, the question can move the address that the
console forwards to. The move lasts until the agent reads the cluster again. See
[What the route saves](../../internals/palette/validate-routes.md#what-the-route-saves).

### A password of a pack

A record holds `********` over each value whose key names a password: see
[A key that names a password](../../internals/palette/profiles.md#a-key-that-names-a-password).
The mask is no value of the cluster. When the values of the cluster, with the
mask of strata, are the values of the record, the question sends the values of
the cluster. When the values differ, the question puts the value of the
cluster in place of each mask at the same path. A mask stays when the cluster
gives no value at its path, or gives the mask too.

### Two records with no cluster

Two records with no cluster get an error that names the commands to use.

`--validate` gives the same error, with its own option:

```text
{{#include ../../output/repave-records-usage.txt}}
```

A record can be the profile side, so give the cluster in place of one record.
Palette then answers for that cluster.

Plain `compare` of the two records needs no cluster, and prints the impact from the table:

```text
{{#include ../../output/repave-records-forward.txt}}
```

### Two clusters behind one name

A cluster and an update that waits, `cluster:<a>` and `cluster:<b>@pending`,
can name two clusters. A name and a uid can name one cluster, so only the reads
show it. Strata then gives the same `usage` error after the reads.

## Ask Palette if it accepts the packs

[Ask Palette if it accepts the packs](../../commands/compare/validate.md) shows
a refusal and the rules that the route does not check. Strata does not check
the packs: Palette does. The answer does not change the result of the
comparison: in that refusal, `compare` exits `1` because the roots differ. One
command can take `--repave` and `--validate`: strata prints the two answers.

### The answer of `--validate` in the JSON

When Palette gives no error, the line is `accepts`:

```text
{{#include ../../output/validate-accepts-lines.txt}}
```

`--json` carries the answer as `paletteValidation`, with `accepts` and each error:

```text
{{#include ../../output/validate-refuses-json.txt}}
```

### A refusal of the whole request

Palette can also refuse the whole request, for example for a pack that the
cloud of the cluster does not support. It answers HTTP `500` with a `code`,
such as `PackSpectroIntegrationNotSupported`, and a `message`. Strata does not
send that request again. It prints the refusal as one `refuses` line with no
pack: `palette    refuses: <code>: <message>`. Each code is in
[Refusals that strata does not send again](../errors.md#refusals-that-strata-does-not-send-again).

One refusal comes as HTTP `403`, `PackValuesOverrideForbidden`, and strata
prints it the same way. Another HTTP error, for example a `403` with another
code, or a `500` with another code, is an error of strata and exits `2`.

### A version that the cluster runs

The `POST` of `--validate` goes to `/v1/spectroclusters/<uid>/validate/packs`,
with the body of `--repave`. A profile version that the cluster runs goes to
another route. For a profile that the cluster runs, the route of the cluster
keeps the tag of the copy that the cluster holds. It checks no sent tag: see
[The sent tag](../../internals/palette/validate-routes.md#the-sent-tag). So
`--validate` sends the packs of the version to
`POST /v1/clusterprofiles/<uid>/validate/packs`.

Here the cluster runs the version, so the comparison is `IDENTICAL`, and Palette still refuses its packs:

```text
{{#include ../../output/validate-running-lines.txt}}
```

The answer holds the errors for each cluster that runs the version. The message
of an error names the clusters. `clusterUid` in `--json` names the cluster that
you asked about. The cost is the same: the cluster document and one `POST`.

### Usage errors of `--validate`

Two profile versions, or two clusters, are a usage error, because Palette
answers for one cluster. So are an edge host and a cluster group.

Strata refuses the pair before any request, as `--repave` does:

```text
{{#include ../../output/validate-usage.txt}}
```

For two records with no cluster, the error names the commands to use: see
[Two records with no cluster](#two-records-with-no-cluster).

### The two rules of the move

The route checks the packs. No validate route checks two more rules of the move,
so strata checks them. It prints a `note` line before the answer of Palette for
each one that it finds. Each rule names its owner in
[The gaps that strata fills](../../internals/palette/profiles.md#the-checks-of-an-update).

- **A required variable with no default value.** The body of the route holds no
  value of a variable. Palette refuses an update that gives such a variable no
  value, with `InvalidVariable` and HTTP 500. For a dropdown variable, Palette
  accepts a default value that is the label of an option. It also accepts a
  default option, the option with the mark `default`. Strata names each
  required variable with no such default that the profile version adds. The
  move of the cluster
  `payments` to `aws-stack@1.1.1` adds `platform_owner`: see
  [The move that the two questions send](#the-move-that-the-two-questions-send).
- **A move of Kubernetes that skips a minor version.** Kubernetes moves one
  minor version at each upgrade. No validate route checks this rule: see
  [What the update checks](../../internals/palette/validate-routes.md#what-the-update-checks).
  A pack can also declare an upgrade window. The route then refuses the move
  with `DependencyPackUpgradeNotSupported`, and the `note` line stays beside
  it, because it names the next step.

The line names the next minor version. `--json` gives the two checks in
`updateChecks`: see [`strata-diff/1`](../documents.md#strata-diff1). `compare`
of two versions of one profile makes the same checks with no option: see
[The checks of a move](../../commands/compare/versions.md#the-checks-of-a-move).
