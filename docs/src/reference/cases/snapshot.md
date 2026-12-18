# More cases of `strata snapshot`

[`strata snapshot`](../../commands/snapshot.md) shows one example for each point. This page gives
the other cases, each with its output.

## The options of the command

### The refs that each option takes

`--macros` takes a profile version, a `cluster:` ref, or a `clustergroup:`
ref. `--shape` needs a `cluster:` ref. With another ref, each is a `usage`
error. `--raw-dir` takes a profile or a cluster. A record that strata reads
from the directory does not say `@pending`, `@draft`, edge host, cluster
group, app profile, or pack.

### The validate option

`--validate` takes `--from-candidate` or a profile version. With `--from-raw`,
`--dir`, or an `@draft`, cluster, edge host, cluster group, app profile, or pack
ref, it is a `usage` error. To ask Palette about a draft, write its candidate
with `strata candidate <ref>@draft -o <file>`. Then give that file to
`--from-candidate`.

If Palette refuses the packs, strata exits `2` with the error
`palette-refuses`, and writes no record. If Palette accepts them, the line
`palette    accepts` says so, as the answer of a check: see
[The look of each line](../formats.md#the-look-of-each-line).

### The JSON of an error and of a set

`--format` needs `--dir`: it sets the format of the report of a set. A record
is always JSON. With `--dir`, `--json` is `--format json`. Without `--dir`,
`--json` writes an error as one JSON line on standard error, also with `-o`.
Give `--quiet` too, so that no progress note shares the stream: see
[Errors](../errors.md).

### The project of a record

`--project` and `--project-name` read the ref in that project, in place of the
configured project, and the record keeps its uid. `--project ''` is tenant
scope. For a set, strata reads each cluster in its own project. A ref
`project:<project>/<ref>` reads in its own project: see [Refs](../refs.md).
See also
[Environments in the projects of one tenant](../../use-cases/projects.md).

## A profile version or a pack version

The cases of
[A profile version or a pack version](../../commands/snapshot/profile-version.md).

### A pre-release above the newest version

When `@latest` skips a pre-release above the version that it takes, the note
`@latest is` names the highest one. So a pipeline that publishes a build on
each merge gets one line.

In
[the sample pipeline](../../internals/sample-pipeline.md#the-pre-release-of-a-merge),
`aws-stack` has pre-releases above `1.1.1`:

```text
{{#include ../../output/pipeline-latest.txt}}
```

`-q` removes the note, as it removes each progress note. An app profile gets the
same note with its ref, such as `@latest is appprofile:shop@1.0.0`. `2.2.8-hotfix`
is a pre-release by SemVer, below `2.2.8`, also when a team means a later build.
Give a later build a higher number, such as `2.2.9`.

### A develop build

A develop build such as `1.1.8.develop` does not parse as a semantic version.
Palette reads it as `1.1.8`. Strata puts it below `1.1.8`, and `@latest` skips
it as a pre-release. A develop build such as `1.2.develop` holds no three
numbers, so Palette reads no version in it. Strata reads it as a pre-release of
`1.2.0`, and `@latest` skips it too.

<div class="playground-demo">

`just playground latest-develop` serves this tenant on this machine, with no key and no cost.

</div>

Here the name has `1.1.8`, `1.1.8.develop`, `1.1.10`, and `1.2.develop`:

```text
{{#include ../../output/latest-develop-list.txt}}
```

`strata list` gives `1.2.develop` last, because it is the highest.

The record takes `1.1.10`, and the note names `1.2.develop`:

```text
{{#include ../../output/latest-develop.txt}}
{{#include ../../output/latest-develop-version.txt}}
```

`1.2.develop` does not parse, so the note does not say `by SemVer`. See
[the rule of `@latest`](../refs.md#rules).

### A version with four numbers

A version with four numbers reads as its first three, and the fourth number puts
it above them. So `10.4.0.1` is above `10.4.0`, and `@latest` gives `10.5.0` over
it. See [the rule of `@latest`](../refs.md#rules).

### The cluster templates of a version

A cluster template links profile versions and applies them to the clusters
that it governs. While a template links a version, Palette refuses a `PUT` of
the whole version and refuses its delete. See
[The lock of a cluster template](../../internals/palette/profiles.md#the-lock-of-a-cluster-template).
Palette shows each template that links the version, so a record does not keep
the templates. A template that links the version does not change the root.

`strata consumers` reads the templates from Palette and counts each one:

```text
{{#include ../../output/retire-template.txt}}
```

See [strata consumers](../../commands/consumers.md). A record of strata 0.18 or
0.19 can hold `source.clusterTemplates`. Strata reads that record and ignores
the field.

### A version with no draft

A version with no draft exits `2` with `no-draft`:

```text
{{#include ../../output/draft-none.txt}}
```

### The registry listing

The pack ref of a profile names its registry by the uid alone. So `snapshot`
reads the names from the registry listing of Palette, with one more request. It
reads the listing only when a pack names a registry. A registry that the key
cannot see gets no `registryName`. The name is outside the root, so a new name
of a registry does not change the root.

When the registry listing answers HTTP 404 or 405, the record holds no names.
Each other error, such as HTTP 403, stops the record, and strata gives the
error. The record of each other subject names its registries in the same way.
`--raw-dir` saves the listing: see
[The saved answers of Palette](#the-saved-answers-of-palette).
`strata list --pack <name>` names the registry of a pack in each version: see
[The registry of each pack](../../commands/list.md#the-registry-of-each-pack).

### The values of a pack record

The values of a `pack:<name>@<version>` record are the defaults that the
registry publishes, so strata reads no schema for them. It writes `********`
over each value whose key names a password. See
[Secrets in the values](../../internals/palette/profiles.md#secrets-in-the-values).

The note `recording pack` names the version that the record takes. For
`pack:<name>@latest`, it also names the highest pre-release that the ref skips:
see [Which version is the newest](../../commands/packs.md#which-version-is-the-newest).

### The secrets that a record keeps

A record holds each pack's values, params, and manifests in full. Strata writes `********` over
each value whose schema format is `password`, in the published version and in
the draft. It does not depend on the mask of Palette. See
[Secrets in the values](../../internals/palette/profiles.md#secrets-in-the-values).

Strata also writes `********` over each value whose key names a password: see
[A key that names a password](../../internals/palette/profiles.md#a-key-that-names-a-password).
It writes it over each value of a Secret in a manifest too: see
[A Secret in the content of a manifest](../../internals/palette/profiles.md#a-secret-in-the-content-of-a-manifest).
`same-release`, `compare`, and `verify` name each masked value. See
[A secret changes in a pack value](../../use-cases/masked-value.md).

### The layouts of the book

The book uses two layouts. The use cases keep one record for each version, at
`releases/<version>/<project>.json`, and one for each cluster, at
`runs/<cluster>.json`. [A team pins each environment](../../use-cases/fan-out.md)
keeps one record for each environment, at `releases/<environment>.json`. Strata
reads both.

`verify` takes a pattern, so a directory of records is one command:
`strata verify "releases/*.json" --summary`. Read them from the store into a
directory first when they live outside the repository.

## A cluster

The cases of [A cluster](../../commands/snapshot/cluster.md).

### A variable in clear

Palette gives the value of each variable that nobody marked sensitive, and
strata writes it as it is. Strata writes no value of a sensitive variable, and
no hash of it.

So a credential in a variable that nobody marked sensitive is in
the record in clear:

```text
{{#include ../../output/secret-values.txt}}
```

### A name that reads as a secret

When the name of such a variable reads as a secret, `snapshot` writes a note on
standard error. The note names the variable as `<profile>.<variable>`, and
never gives its value.

A name reads as a secret when it holds `secret`, `password`, `passwd`, or
`token`, in upper case or lower case. A name that holds `api` or `private`, and
then `key`, reads as a secret too. The two words can have one character between
them, as in `api_key`. A value counts when it is not empty and holds no
template, `{{`.

The name is only a guess, so the note changes no exit and no root. Strata
examines the names of the variables, and not the text of a value. So a secret
in a variable with another name gets no note. Strata does not examine the
values of a pack: there, the same words name many settings that are no secret.
`-q` hides the note. A set of clusters names the variables in its report: see
[A secret in a set](#a-secret-in-a-set).

### The masks of a cluster record

The values of each pack hold the masks of a profile record. Strata reads the
schema of each pack, and writes `********` over each value whose format is
`password`: see
[Secrets in the values](../../internals/palette/profiles.md#secrets-in-the-values).
So a profile record and the record of a cluster that runs it hold the same
mask.

### The tiers that a record carries

The record also keeps the labels of the cluster, in `source.cluster.labels`.
A tier is in the record only when Palette gives the part of the document that
it reads. So a record names the tiers that it carries. `compare` of two cluster
records names each tier that differs, and each field in it. See
[Two clusters on one release differ](../../use-cases/cluster-tiers.md).

### The policy tier

[The policy tier](../documents.md#the-policy-tier) gives each field of the tier.

For another HTTP error than 404 or 405 on the bindings or the namespaces, strata
still writes the record, and the exit is 0. The tier does
not hold the field, so its hash does not cover it. `errors` of the tier holds
the error. Strata asks again after an HTTP 5xx, so it records an HTTP 500 only
after the last retry. A 5xx with the code of a refusal gets no retry: see
[Refusals that strata does not send again](../errors.md#refusals-that-strata-does-not-send-again).

Here Palette refuses the role bindings of the cluster `payments` with HTTP 500
and the code `OperationForbidden`. This is its answer to a key whose role does
not give `cluster.get`: see
[Cluster tiers](../../internals/palette/clusters.md#cluster-tiers).

The record notes that the role bindings are unavailable:

```text
{{#include ../../output/tiers-forbidden-record.txt}}
```

The tier holds the error in `errors`, and not the field in `fields`:

```text
{{#include ../../output/tiers-forbidden-errors.txt}}
```

An error is not a change of the cluster.

`compare` and `verify` do not compare
a field that one of the two records could not read, and a note names it:

```text
{{#include ../../output/tiers-forbidden-verify.txt}}
```

### An edit of a binding or of a namespace

A person can edit the subjects of a binding, or the quota of a namespace, and
the uid stays. The hash of the tier changes, and `compare` and `verify` name
the field. Here a person added the user `fred@example.com` to the binding of
the cluster `search`, in
[More of the cluster than its release](../../commands/snapshot/cluster.md#more-of-the-cluster-than-its-release).
Stage 5 of [tiers.sh](../../development/live-runs.md#tierssh) changes the
subject of a binding on a live cluster, and `compare` and `verify` name it.

### The policy tier of an older record

A record that an older version of strata wrote holds `resources` and `rbac` in
place of `rbacs` and `namespaces`. They are the references to the bindings and
the namespaces, with their uids. When one of two records holds them, `compare` and
`verify` compare only `osPatch`, `lifecycle`, `machineHealth`, `timezone`, and
`fips`. So the older record still verifies. Record the cluster again to compare
all the fields.

A record that strata 0.18 wrote holds `agentUpgrades`, with the value `allowed`
or `paused`, in place of `spectroComponentsUpgradeForbidden`. When only one of
two records holds it, `compare` and `verify` compare each other field, and not
these two. So the older record still verifies. Two records of strata 0.18
compare on each field.

### A role binding of the system

Palette can give a cluster a role binding of the system: an item of the
bindings route with `spec.isSystem` true. Palette gives each binding of such an
item only with the subject that is the user of the key. So the keys of two
users read different bindings for one cluster: see
[Cluster tiers](../../internals/palette/clusters.md#cluster-tiers).

Strata keeps each such binding out of `rbacs`, so the hash of the tier does not
cover it. The tier names each one in `systemRbacs`, beside `fields`, in the
form of `rbacs`. `compare` and `verify` do not compare `systemRbacs`. So a
pipeline can write a record with its key, and a job can verify it with the key
of another user.

Here fred and wilma record the cluster `payments`, each with a key of their
own. The two records have one hash of the policy tier.

Each record names the
binding of the system that its key reads:

```text
{{#include ../../output/tiers-system.txt}}
```

`compare` of the two records finds no change of a tier:

```text
{{#include ../../output/tiers-system-compare-lines.txt}}
```

A record of strata 0.33.0 and before holds a binding of the system in `rbacs`.
`verify` of such a record names the policy tier at that binding, and the exit
does not change. Record the cluster again. Stage 10 of
[tiers.sh](../../development/live-runs.md#tierssh) records a cluster with such a
binding with the keys of two users.

### The shape on each cloud

[The shape tier](../documents.md#the-shape-tier) gives the fields of the tier on
each cloud type.

A change of an override on a pool shows in `compare` as a change of the shape
tier. It names the field, such as
`shape.pools[name=worker-pool].overrideHealthCheckConfiguration`. It changes no
root.

When the document of the cluster names no cloud config, `--shape` has nothing
to read. It stops with the error `no-cloud-config`, and writes no record.

Here the cluster `lab` runs on vSphere:

```text
{{#include ../../output/shape-vsphere-record.txt}}
{{#include ../../output/shape-vsphere.txt}}
```

A record that an older version of strata wrote has no `cloudType`. When one of
two records has none, `compare` and `verify` compare only the fields that the
older record holds. So the older record still verifies. Record the cluster
again to compare all the fields of its cloud.

### An update that waits

These fields are not part of the root: they are Palette's statement about the
copy, and the copy is the same with or without them. `compare` and `list
clusters --detail` say when a cluster is behind. See
[Whether an update waits](../../commands/snapshot/cluster.md#whether-an-update-waits).

### A repave that waits

Strata reads `GET /v1/spectroclusters/{uid}/repave/status` only when a repave
waits. That answer holds the values of the pack on each side of the change.
The record keeps the names of the keys, and no value. When Palette answers that
request with an HTTP error, strata still writes the record.
`errors.pendingRepave` then holds the error in place of `pendingRepave`, and the
note of `compare` and `verify` gives it in place of the reasons.

These fields are not part of the root: the copy that the cluster runs is the
same. See
[Whether a repave waits](../../commands/snapshot/cluster.md#whether-a-repave-waits).

### The pending record after the update

`verify` of a pending record reads the update that waits again. Once the
cluster takes the update, nothing waits, and the cluster runs the root of the
pending record: a live run shows it. See
[Cluster copies](../../internals/palette/clusters.md#cluster-copies).

### The macros of a profile version

A macro is a name and a value that a tenant or a project defines. The values
and the manifests of a profile can read one as `{{.spectro.macro.<name>}}`, and
Palette gives it its value when it applies the profile. An edit of a macro does
not move the root. Each report names the macros that the content uses.

For a profile version, the value is the one that Palette gives at the scope of
the version, with no cluster.

The record holds the digests in
`source.macroValues`:

```text
{{#include ../../output/macros-record-version.txt}}
{{#include ../../output/macros-digests-version.txt}}
```

`verify` reads the values again, and reports each macro that has another value
now:

```text
{{#include ../../output/macros-verify-version.txt}}
```

When the macro gets another value, a record of the version without the digests
still verifies, and names the macro:

```text
{{#include ../../output/macros-verify-release.txt}}
```

### The macros of a cluster group

For a cluster group, the value is the one that Palette gives for the group.

The
record holds the digests in `source.cluster.macroValues`, as a cluster record
does:

```text
{{#include ../../output/macros-record-group.txt}}
{{#include ../../output/macros-digests-group.txt}}
```

`verify` of the record of the cluster group reads the values again:

```text
{{#include ../../output/macros-verify-group.txt}}
```

## Edge hosts, cluster groups, and app profiles

The cases of
[Edge hosts, cluster groups, and app profiles](../../commands/snapshot/other-objects.md).

### The params of an app tier

The params of a tier also hold `installOrder`, the install order of the tier,
and `containerRegistryUid`, the registry of its image, when Palette gives them.
The author of the app profile sets each one, as for a property. So the root
covers them, and a change of the install order changes the root. A property
whose name ends with `password`, in capitals or not, holds `********`: see
[A key that names a password](../../internals/palette/profiles.md#a-key-that-names-a-password).

The record lists the tiers by `installOrder`. A tier with no `installOrder` is
at 0, and tiers of one order keep the order in which Palette lists them. So an
app profile whose tiers have no install order keeps the root of an older record.

### The config that a cluster group gives

Palette gives the values as a person writes them, with no mask, and the values
have no schema. So strata finds a secret by its key. Strata writes `********`
over each value whose key ends with `password`, in capitals or not, at each
depth. Strata does not mask an empty value, a map, a list, or a value that holds
a variable or a user macro, `{{.spectro.macro.NAME}}`. A macro keeps its name,
so the record shows which macro a value names.

The record holds no digest of a macro of the values of the group, also with
`--macros`. `--macros` digests the macros of the values and the manifests of the
packs alone. The code of Palette resolves no macro in the values of a group: see
[What the source of Palette says](../../internals/palette/limits.md#what-the-source-of-palette-says).

Here the values of the group hold `database.password`:

```text
{{#include ../../output/group-policy-values.txt}}
```

When the values can hold an alias, strata also writes `********` over each
scalar that is the same as a masked value. See
[An alias of a masked value](../../internals/palette/profiles.md#an-alias-of-a-masked-value).
Values that can hold the tag of binary data stop the record with `serialize`:
see
[The tag of binary data](../../internals/palette/profiles.md#the-tag-of-binary-data).

### Values with no canonical form

The hash covers the mask, so a new password does not change the tier. This holds
for values with no canonical form too, such as a template with no quotes. The
record then holds `values` as `null`, and `valuesHash` is the hash of the
masked text. Such values with no password keep the hash that strata 0.27.0 gave.
A new password changes the tier of values that the parser cannot read: see
[Values that the parser cannot read](../../internals/hashes.md#values-that-the-parser-cannot-read).

Here the values of a group hold a template with no quotes and a password:

```text
{{#include ../../output/group-template-values.txt}}
```

A person gives the group a new password, and the record still verifies:

```text
{{#include ../../output/group-template-verify.txt}}
```

If strata cannot mask a password in such values, a snapshot, `verify`, and
`compare` give the error `serialize` and exit `2`. A record taken again gives the
same error. Quote the template, or change the block scalar in the values of the
group.

### A group record of an older release

A record of strata 0.27.0 or before of a group with a password has the hash of
the text with each password in clear. So its tier differs from a new record.
Take the record again when strata can mask the password.

A record of strata 0.19 or before holds each password in clear. `compare` and `verify`
write the mask over its values before they compare, so the record still
compares. A secret under another key, such as a password in a URL, stays in
clear.

## A set of clusters

The cases of [A set of clusters](../../commands/snapshot/set.md).

### The file and the project of each record

The set holds the clusters in each project the key can read. Each record is
`<cluster name>.json`, or `<name>.<uid>.json` when two clusters of the set have
one name, and each cluster is read in its own project. A virtual cluster that
carries the label is in the set: see
[The virtual clusters](../../commands/list.md#the-virtual-clusters). Each line
names the cluster by its ref, `cluster:<uid>`, and then by its name.

### The registry listing of a set

Strata reads the registry listing one time for each project of the set, and
each record of that project takes its names from it. When the listing answers
HTTP 404 or 405, strata also reads it one time for the project, and the records
name no registry. See [The registry listing](#the-registry-listing).

### A secret in a set

An entry of the report also has `secretLikeVariables` when its record holds a
variable in clear whose name reads as a secret. See
[A name that reads as a secret](#a-name-that-reads-as-a-secret). It names the
profile and the variable, and holds no value.

The note on standard error names the file of the record:

```text
{{#include ../../output/secret-set.txt}}
{{#include ../../output/secret-set-json.txt}}
```

### The other formats of the report

`--format markdown` writes a table for a pull request comment, and `--compact`
writes the JSON on one line. The exit code is the same in each format. An
error of the query itself, such as a filter that does not exist, writes no
document. With `--json --quiet`, standard error then gets one JSON line: see
[Errors](../errors.md).

## A record with no network

The cases of [A record with no network](../../commands/snapshot/no-network.md).

### The saved answers of Palette

Strata reads a saved file with the rule of
[Numbers](../../internals/hashes.md#numbers), as it reads an answer of Palette.
A number that its float does not hold is its text, and the saved file holds that
text in quotes. So `--from-raw` builds the record of the fetch.

`registries.json` keeps the registry listing of Palette, when the record read
it for the name of the registry of each pack. So `--from-raw` gives each pack
the same `registryName`. A directory with no `registries.json` builds a record
with no `registryName`, and the same root. See
[The registry listing](#the-registry-listing).

`profile.json`, `cluster.json`, and `manifests.json` keep the values of each
pack. The read already wrote `********` over each value whose schema format is
`password`: see
[Secrets in the values](../../internals/palette/profiles.md#secrets-in-the-values).
Before the save, strata writes `********` over each value whose key names
a password, and over the console address of a pack of virtual machines. The
record of the directory is the record of the fetch.

When the parser cannot read the values of a pack, and they can hold a password, the save gives `serialize`.
The message names the pack, and strata writes no file. See
[A key that names a password](../../internals/palette/profiles.md#a-key-that-names-a-password).

`manifests.json` and `manifest-entities.json` keep the content of each
manifest. Before the save, strata writes `********` over each value of `data`
and `stringData` of each Secret in the content. It writes `********` over each
field that holds the digest of the content of such a manifest too, also in
`profile.json` and `cluster.json`. When
the parser cannot read content that can hold a Secret, the save gives
`serialize`, which names the manifest. A key that holds a copy of a masked
value gives it too. See
[A Secret in the content of a manifest](../../internals/palette/profiles.md#a-secret-in-the-content-of-a-manifest).

`notifications.json` keeps the notifications of a cluster. Palette serves the
full values of a pack in each event, and these values can hold a password.
Before the save, strata writes `********` in place of each `packValues`,
`appTierValues`, and `appTierProperties` that is not empty. Strata masks all of
the values, not only the fields that `passwordFields` names. Strata reads none
of these fields, so `--from-raw` builds the same record.

An event of a manifest gives the digest of its content in `manifestDigest`, or
in `appTierManifestDigest` for a tier. The content can hold a Secret, so strata
writes `********` over each such digest too. Strata reads neither field.

`repave.json` keeps the repave that waits for approval, when one waits. Each
reason of Palette holds the values of the pack on each side of the change, with
the value of each macro in its place. A macro value can be a secret. Before the
save, strata writes `********` in place of each value that is not empty.

Each side also names each manifest of the pack, with the digest of its content.
The repave gives no content, and the content can hold a Secret. So strata
writes `********` over each such digest too. Strata reads only the code, the
message, the pack name, and the keys, so `--from-raw` builds the same record.

`cluster.json` keeps the document of the cluster. `--raw-dir` takes no cluster
group, but a program can save a group with `RawCluster::save_dir`. Palette
gives the values of a group with no mask, and they can hold a password. Before
the save, strata writes `********` over each password, with the rule of the
[record](#the-config-that-a-cluster-group-gives). When strata
masks a value, it writes the values again from their canonical form, with no
comments. So the record of the directory is the record of the fetch.

Some values have no canonical form, because a key is a map or a list, or two
keys of one map have the same text. An example is a template with no quotes,
`host: {{ .spectro.var.host }}`. Strata still finds each password in such
values, also under a key with a tag. It changes the line of the password, and
the rest of the text stays, with its comments. When it cannot change one line,
for example for a block scalar, it writes the values again from the parsed YAML.
Two keys that differ only in a tag stay two keys: see
[Two keys with the same text](../../internals/hashes.md#two-keys-with-the-same-text).

A parser cannot write a key that is a map. Then `save_dir` gives `serialize`
and writes no file. A snapshot of the group gives the same error, because the
`valuesHash` of its record needs the same mask. The record of such values holds
`valuesParseError`, and `valuesHash` covers the masked text. So the `valuesHash`
of the directory is the `valuesHash` of the fetch.

The parser cannot read some values, for example values with two equal keys, or
with a line that does not parse. Strata cannot find each password in such
values, so `save_dir` saves no such values. It gives `serialize`, which names
`cluster.json`, and writes no file. A snapshot of the group still works, and
its record holds no values: see
[Values that the parser cannot read](../../internals/hashes.md#values-that-the-parser-cannot-read).

`rbacs.json` and `namespaces.json` keep the role bindings and the namespaces
of a cluster. A directory that an older version of strata saved has neither.
The `policy` tier of its record then holds `null` for them.

`errors.json` keeps why Palette did not give the notifications, the repave,
the role bindings, or the namespaces of a cluster. It holds each answer of
Palette that is an error. Strata writes the file only when it holds an error.
So `--from-raw` gives the record of the fetch, with the same errors. A
directory that an older version of strata saved has no `errors.json`, so its
record holds no error.
