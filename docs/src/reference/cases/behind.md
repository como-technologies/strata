# More cases of `strata behind`

[`strata behind`](../../commands/behind.md) shows one example for each point. This page gives
the other cases, each with its output.

## The rules of a newer version

A pin that is behind names the newer versions, newest first:

- **A newer version** is one that a person can move to. A version that Spectro
  Cloud disabled or deleted is not, and a version for none of the clouds of the
  pinned version is not either. A pre-release is not one, unless the pin is a
  pre-release or the option `--pre-release` asks for it: see
  [A pre-release](#a-pre-release). See
  [A pack that supports a cloud](../../internals/palette/packs.md#a-pack-that-supports-a-cloud).
  A deprecated version is, and it says so. See
  [Pack states](../../internals/palette/packs.md#pack-states).
- **A newer version that drops an architecture** says so: `1.36.2 (drops arm64)`.
  The registry names the processor architectures of most versions, `amd64` or
  `amd64,arm64`, and a newer version can support fewer than the pinned one.
  Strata says nothing when the listing names the architectures of only one of
  the two. See
  [The architectures of a version](../../internals/palette/packs.md#the-architectures-of-a-version).
- **A floating tag**, such as `LTS__24.x`, names a version that changes.
  Strata reads the version that the tag names now, and shows it as `now`. It
  also reads a tag that names a disabled or a deleted version. A pin of an
  older version is behind the version that the tag names. `LTS__20.4.x` names
  20.04, so a pin of 20.04 under it is behind only 22.04 and 24.04.
- **Palette moves a profile under a floating tag only when the profile keeps
  the values of the pack**. A profile with values of its own stays on its
  version, and Palette shows the update to a person. Until the person applies
  it, the record pins the older version, and `behind` names the version that
  the tag names now. A live run shows it: see
  [Tag names](../../internals/palette/packs.md#tag-names).
- **A version that Palette does not serve in the tenant** is not a newer
  version. In a FIPS tenant, it is a version that is not FIPS compliant. See
  [The FIPS rule](../../internals/palette/packs.md#the-fips-rule).
- **A pinned version that the registry no longer lists**, or does not serve in
  the tenant, says so, as `the pinned version is absent`.
- A pack with no registry, such as a manifest pack, has no pins.

## The next patch

The line `next patch` names the newest patch of the minor version of the pin. It
comes when the newest version is of another minor version, as `1.36.2` is for the
pin `1.35.3`. A pin with no newer patch of its own minor version has no line
`next patch`. A team can take the patch before the move. The line gives the
command that says what the move to the patch does, and strata sends no request for
it.

Run the command:

```text
{{#include ../../output/behind-next-patch.txt}}
```

The command names the registry of the pin by its name, or by its uid when the
name holds a `/`. A pack ref ends the registry at the first `/`: see
[Refs](../refs.md#rules).

`--json` gives the patch in `pins[].nextPatch`. A script reads the patch there,
and does not split a version:

```text
{{#include ../../output/behind-next-patch-json.txt}}
```

## The JSON of `--behind-only`

On many records, most rows are current. `--json` keeps each pin and each profile
version, because `--since` reads all the pins of the previous run. To keep the
pins that are behind in a script, select them with `.pins[] | select(.behind)`.

## The owner of a pin

The record names the profile of each pack that the cluster reconciled, in the
tier `running`: see
[More of the cluster than its release](../../commands/snapshot/cluster.md#more-of-the-cluster-than-its-release).
When the record holds no tier `running`, or the tier does not name the pack, the
line gives the title of the record. A record of a cluster group holds no such
tier.

`--json` keeps the title of the record in `subject`, and gives the title with the
profile in `owner`:

```text
{{#include ../../output/behind-owner-json.txt}}
```

## A pre-release of a profile

`--pre-release` names the pre-release of a profile too:

```text
{{#include ../../output/behind-profile-pre-release-lines.txt}}
```

## The checks of a profile move

- **Strata adds no rule of a change.** The level, the flags, and the packs come
  from the comparison. See [Change flags and impact](../impact.md).
- **The bump of a profile version has no `palette accepts` line.**
- **Strata names two checks of the move.** A line names each required variable
  with no default value that the newest version adds. A dropdown variable does
  not count when it has a default option, or a default value that is the label
  of an option. Palette refuses an update
  that gives such a variable no value, with `InvalidVariable`. The profile
  version 1.0.0 in
  [The pins that are behind](../../commands/behind.md#the-pins-that-are-behind) has
  this line for `platform_owner`. Another line names a move of Kubernetes that
  skips a minor version: see
  [A move that skips a minor version](#a-move-that-skips-a-minor-version).
- **`bump.updateChecks` gives both checks.** `compare` of the two versions gives
  them in `updateChecks`: see
  [The checks of a move](../../commands/compare/versions.md#the-checks-of-a-move).
- `--no-impact` skips the comparison, as it skips the comparison of a pin.

## The carriers

- **The profile versions** are the versions that a record of the pin holds: see
  [Newer versions of a profile](../../commands/behind.md#newer-versions-of-a-profile).
  A version whose template holds no pack of the name of the pin, such as another
  profile of a cluster, gets no line. A version with no newer version gets no
  line.
- **A newer version of the pack** follows the rule of the pin: see
  [A pre-release](#a-pre-release).
- **A version that strata cannot read** gives a line that starts with
  `strata could not read which newer version`, and ends with the error. The pin
  stays behind, and the exit does not change.

### The carriers in a script

`--json` gives the chain in `pins[].carriers[]`: see
[`strata-behind/1`](../documents.md#strata-behind1).

```text
{{#include ../../output/behind-carrier-json.txt}}
```

No route of Palette names the profile versions that pin a version of a pack. So
strata reads the template of each newer version from its document,
`GET /v1/clusterprofiles/{uid}`, as `list --pack` does. It reads only the newer
versions of a profile version that holds a pin that is behind, one request for
each. It reads them newest first, and it stops at the first version that carries
a newer version of the pack.

Strata already read the document of the newest version for the time of its
create, so that version costs no second request. `--no-impact` does not skip these
reads. With `--pin`, strata reads no profile version, so a pin has no line of a
carrier.

## A key that no record pins

A key of `--pin` that no record pins from a registry is a `usage` error. Strata
checks the key after it reads the records and before it connects to Palette. So
the error needs no key:

```text
{{#include ../../output/behind-pin-none.txt}}
```

Exit `2`. A pack with no registry, such as a manifest pack, has no pins, so it
gives the same error.

`--pin` and `--no-impact` cannot go together. `--pin` compares the move and asks
Palette about it, and `--no-impact` skips both. Strata refuses the pair with exit
`2`, and it sends no request.

## A pre-release

A pipeline can publish a pre-release for each build, such as `1.66.0-rc.1`. Strata
orders versions by Semantic Versioning, as Palette does: see
[The version that Palette calls the latest](../../internals/palette/packs.md#the-version-that-palette-calls-the-latest).
A pre-release is below its version, so it is no newer version of a pin that is
not a pre-release.

Here the registry has `csi-aws-ebs` `1.66.0-rc.1`, and the record pins `1.65.0`:

```text
{{#include ../../output/behind-pre-release.txt}}
```

`--pre-release` names the pre-release as a newer version:

```text
{{#include ../../output/behind-pre-release-lines.txt}}
```

A pin that is a pre-release is behind its final version and each later version.
`1.0.1-g0123456789ab` is behind `1.0.1`. Strata names each later pre-release too,
because the pin follows the pre-releases. Two pre-releases of one version
compare by their identifiers, as the rules of Semantic Versioning say. So the
text of a hash, not the time of the build, orders `1.0.1-g0123456789ab` and
`1.0.1-g0123456789ac`. Pin the final version, and not a pre-release.

A develop build such as `1.66.0.develop` is a pre-release too: it is below
`1.66.0`. A version with four numbers is not: `1.65.0.1` is above `1.65.0`, and
below `1.66.0`. A text with two numbers and a tail of text, such as
`1.66.develop`, is a pre-release of `1.66.0`. So `--pre-release` names it as
newer than `1.65.0`. It is below `1.66.0.develop`. See
[the rule of `@latest`](../refs.md#rules).

## What behind asks Palette

The answer of Palette is the answer of a check.
[The look of each line](../formats.md#the-look-of-each-line) gives its
place and its look. Strata prints `palette accepts` only when it asked each
record and each request answered.

`--json` gives the answer in `bump.paletteValidation`: the code, the message of
Palette, and the clusters of each error. A request that failed, and a record
that strata did not ask, are in `bump.paletteValidationError`.

```text
{{#include ../../output/behind-refused-json.txt}}
```

Strata asks once for each record that pins the pack in the project of the pin.
The answer holds the errors of all the records:

- A record of a profile version that Palette holds goes to
  `POST /v1/clusterprofiles/{uid}/validate/packs`. The body has the packs of the
  record, with the newest version of the pack in the place of the pin. That
  version has its default values. Palette checks the body against each cluster
  that runs the version.
- A record of a cluster goes to the same route. The uid is the uid of the
  profile that holds the pin: the profile version that the cluster runs. The
  body has the packs of that profile as the cluster runs them. The newest
  version of the pack replaces the pin. Palette checks the body against each
  cluster that runs the version, this cluster too.
- A candidate, a pack record, an edge host, a cluster group, and an app profile
  get no request. The update that waits for a cluster gets none.

Strata does not send the bump of a cluster record to the route of the cluster,
`POST /v1/spectroclusters/{uid}/validate/packs`. For a profile that the cluster
runs, that route keeps the tag of the copy that the cluster holds, and it checks
no sent tag. So it accepts each move, also a move to a version that the
registry does not have. See
[The validate routes](../../internals/palette/validate-routes.md#post-v1spectroclustersuidvalidatepacks).

A record of a cluster and the record of the profile that the cluster runs pin
the same packs. So `behind` gives them the same bump: the same newest version,
the same impact level, and the same change flags. They also get the same
question and the same answer of Palette.

This is the record of the cluster `payments`, which runs `aws-stack@1.1.11`:

```text
{{#include ../../output/behind-cluster.txt}}
```

The message of an error names the clusters. See
[The upgrade dependency](../../internals/palette/validate-routes.md#the-upgrade-dependency)
for the field.
When Palette refuses a move, strata reads the document of the profile version.
It keeps the clusters that run the version and that the message names. This
holds for a record of a cluster too.

Strata asks in the project of the first record that pins the pack, because
Palette answers in the project of the connection. It does not ask a record of
another project. It counts the records of another project that it can ask.
The line `palette gave no answer` says how many, as in
`1 record of project <project> was not asked`.

A refusal that Palette gave stands, and this line comes under it. A record that
gets no request, such as a pack record, adds nothing to the count.
[The validate routes](../../internals/palette/validate-routes.md#post-v1clusterprofilesuidvalidatepacks)
states what each route checks.

`--no-impact` sends none of these requests. Without it, strata sends one request
for each record that it asks about, for each pin that is behind. It reads the
document of each cluster record one time. When Palette refuses a move, strata
takes the names of the clusters from the document of the profile version. It
reads that document one time in each project: see
[The reads of behind](#the-reads-of-behind).

## A move that skips a minor version

`palette accepts` covers the packs of the move. Kubernetes moves one minor
version at each upgrade, and no validate route checks the minor step. Palette
refuses the move at the update, with `K8sUpgradeNotSupported`. It also refuses
it at the `PUT` of a draft and at the publish, for a profile version that a
cluster runs. The code of Palette shows it; no live run shows it yet. So strata
makes the check, and Palette is the owner of the rule: see
[The checks of an update](../../internals/palette/profiles.md#the-checks-of-an-update).

Here the record pins `kubernetes` 1.34.9, and the newest version is 1.36.2:

```text
{{#include ../../output/behind-skip.txt}}
```

The line under the `bump to` line says that the move skips a minor version. The
skip line is a check of strata, and not an answer of Palette, so the answer of
Palette keeps its place. The skip line names the next step: the newest version
of the next minor version in the registry, here 1.35.6. When the registry has no
such version, the line ends with `move to a version of 1.35 first`.

- **The check holds for each pack of the `k8s` layer**, on each cloud, such as
  `kubernetes-eks`. A move of more than one minor version skips. A move to a
  higher major version skips too.
- **Strata compares the pinned version** with the version of the move.
- **A version in which strata reads no version**, such as `1.29.x`, gets no
  check.
- **A pack can also declare an upgrade window**, such as `kubernetes` of the
  Public Repo. The route checks the window, so the last line is then
  `palette refuses: DependencyPackUpgradeNotSupported`, with the clusters. The
  skip line stays, because it names the next step. See
  [The upgrade dependency](../../internals/palette/validate-routes.md#the-upgrade-dependency).

`--json` gives the skip in `bump.updateChecks.skippedMinor`. The field gives no
code of Palette:

```text
{{#include ../../output/behind-skip-json.txt}}
```

The check sends no request. `--no-impact` skips it with the bump. See
[What the update checks](../../internals/palette/validate-routes.md#what-the-update-checks)
for the live result, and [validate-packs.sh](../../development/live-runs.md#validate-packssh)
for the live check.

## A pin that is current against an older copy

Palette keeps a copy of each registry, and a sync job refreshes the copy.
`behind` compares each pin with that copy, as `verify` of a pack record does.
When the last sync of a registry did not complete, the copy is the copy of an
earlier sync.

A pin that is `current` is then current against that older copy, and its line
names the sync:

```text
{{#include ../../output/behind-stale.txt}}
```

- `; a sync of the registry is in progress since <time>, and the last complete
  sync of the registry started <time>`: a sync runs now. The copy is the copy
  of the last complete sync until the sync that runs completes.
- `; the last complete sync of the registry started <time>; the last sync of
  the registry failed: <message>`: the last sync failed. The message is
  from Palette. The copy is the copy of the last complete sync.
- `; the recovery of the sync is <state>: <message>`: a sync stopped before
  its end, and Palette recovers it. This note can follow each of the notes
  above.

A sync can stay in progress for a long time: see
[The sync of a registry](../../internals/palette/packs.md#the-sync-of-a-registry).
Live runs showed the note with the Bitnami registry of the tenant while its
sync was in progress: see [packs.sh](../../development/live-runs.md#packssh).

A pin whose registry completed its last sync has no note. Palette shows the
sync of each registry, and the copy is the copy of the last run. A pin that is
behind has no note either: a newer version in the copy is a newer version in
the registry. `--json` gives the sync in `pins[].registrySync`, with the fields
of `verify.registrySync`: see
[The sync of the registry of a pack record](../../commands/verify.md#the-sync-of-the-registry-of-a-pack-record).
When strata cannot read the sync, the pin stays current, and
`pins[].registrySyncError` gives the reason.

When Palette gives the registry of a pin no sync status, the line of the pin
is `current` with no sync note. `--json` then gives no `pins[].registrySync`
and no `pins[].registrySyncError`. Palette gives no sync status when it does
not sync the registry: `isSyncSupported` is then `false`. See
[The sync of a registry](../../internals/palette/packs.md#the-sync-of-a-registry).

## What arrived since the last run

Keep the JSON of a run, and give it to the next run with `--since`. Each pin then
names the newer versions that the previous run did not know:

```text
{{#include ../../output/behind-last-week.txt}}
{{#include ../../output/behind-since-lines.txt}}
```

Last week the registry had no `csi-aws-ebs` 1.65.0. Today it has, and the report
names it as arrived. A pack that the previous run had no pin of names no
arrival.

`--since` takes a `strata-behind/1` document, by the rule of the records (see
[The documents](../compatibility.md#the-documents)). A report of
another `strata-behind` id is `unsupported-schema`, which names both ids. A file
of another document, such as a record, or of no document is a `usage` error.

The registry also says when Palette first listed each version: `listed since`
under a pin that is behind, and `newer[].listed` in the JSON.

## A pin that strata cannot check

Here the record is a candidate with a chart from a registry that Palette does
not sync:

```text
{{#include ../../output/nodigest-chart-behind.txt}}
```

Exit `2`: strata could not check a pin, and the line under the pin says why.
Palette lists a pack of such a registry only while a profile pins the
pack, so the registry has no version to compare with. See
[A pack that Palette makes at the create](../../internals/palette/packs.md#a-pack-that-palette-makes-at-the-create).
The JSON keeps the error on the pin, with `unsynced`: see
[Errors](../errors.md).

## The reads of behind

- Strata connects one time for each project of the pins and of the profile
  versions. A pin or a profile version is in the project of the first record that
  holds it. For each project, strata reads each listing of the registries one time.
- Strata reads each pack of each registry one time, in the project of the
  first record that pins it. It reads the paged listing of the versions, and the
  tags of the pack in the registry. With `--pin`, it reads the one pack of the
  key.
- For each registry with a pin that is current, strata also reads the sync of
  the registry one time. It comes from the summary listing of its kind.
- When strata cannot connect for a project, each pin of that project has the
  error. Strata still reads the pins of the other projects.
- Strata reads the document of each profile version one time in each project,
  and the document of its newest version. Each part of `behind` reads that one
  copy. The parts are the newer versions, the time of the create, the move, the
  carriers, and the names of the clusters in a refusal. The comparison of the
  move also reads the pack manifests and the variables of the two versions.
  `--no-impact` skips the comparison, and not the other reads. With `--pin`,
  strata reads no profile version.
- `--no-impact` skips the comparison of each bump and the question to Palette.
  The comparison costs two pack reads for each pin that is behind. For a profile
  version that is behind, it reads the pack manifests and the variables of the
  two versions. See
  [The move to the newest profile version](../../commands/behind.md#the-move-to-the-newest-profile-version).
