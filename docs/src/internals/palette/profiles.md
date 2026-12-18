# Profiles

## Edits in place

A person can edit a published profile version through the API
([Update a cluster profile](https://docs.spectrocloud.com/profiles/cluster-profiles/modify-cluster-profiles/update-cluster-profile/)).
The version keeps its uid and its number, stays published, and no new version
appears. A pack can also be pushed again under one version, with
`spectro pack push --force`
([Spectro CLI reference](https://docs.spectrocloud.com/registries-and-packs/spectro-cli-reference/))
or `oras push`. A published profile that pins the version with the values of
the pack follows such a push at the next sync of the registry. It needs no
request from a person. See
[A pack version pushed again](packs.md#a-pack-version-pushed-again).

This is why [`strata verify`](../../commands/verify.md) exists. A record of a
version from before one of these changes exits `1` with `DRIFT`, and names the
change. The changes are a person's edit, a push that the version followed, and a
move of a floating tag. A record of a cluster's copy from before the cluster
accepted an update does the same. `DRIFT` says that the object changed. The
audit log of Palette says who changed it, and when: see
[The audit log](#the-audit-log).

An edit through the API keeps the uid of each manifest. The live example sends
each uid back, and a cluster copy still names it.

The variables are the exception. Palette refuses a change of the variable
definitions of a version that a cluster uses. It says "you must create a new
version of your cluster profile before you can modify the variables"
([Modify cluster profile variables](https://docs.spectrocloud.com/profiles/cluster-profiles/create-cluster-profiles/define-profile-variables/modify-cluster-profile-variables/)).
The packs, the values, and the manifests have no such rule.

A reorder is an edit in place too. Palette accepts a `PUT` of a published
version with the same packs, values, and manifests in the other order. Palette
stores it in the new order, and audits it as an update of the profile. It
accepts the reorder for the four infrastructure layers of a version a cluster
runs as well.
In that reorder, the CSI layer is first and the OS layer is last. `verify` on a
record from before reports `DRIFT` and
`note: pack order changed between the two profiles`.

## Secrets in the values

The schema of a pack can give a value the format `password`. Palette writes
`********` over such a value when it serves the published packs of a profile
([Pack constraints](https://docs.spectrocloud.com/registries-and-packs/pack-constraints/)).
It does not write it over an empty value, or over a value that holds a
variable, `{{.spectro.var.NAME}}`. A record of a published version holds
`********`, and not the secret.

The export of a profile masks the values too. The code of Palette also masks the
copies of the profiles in the document of a cluster. No live run shows it: see
[What the source of Palette says](limits.md#what-the-source-of-palette-says).
So a profile record and a cluster record hold the same mask.

The root covers the mask and not the secret: two versions that differ in a
secret alone have one root. `same-release`, `compare`, and `verify` name the
pack and the path of each masked value. See
[A secret changes in a pack value](../../use-cases/masked-value.md).

Palette does not do this for the packs of a draft. A draft is the content of a
`PUT` with no publish. A profile that was never published has only a draft.
`GET /v1/clusterprofiles/{uid}` gives `spec.draft.packs` with each secret in
clear.

When the profile has a draft,
`GET /v1/clusterprofiles/{uid}/packs/manifests` serves the packs of the draft.
These facts come from the code of Palette. No live run checks them: see
[What the source of Palette says](limits.md#what-the-source-of-palette-says).

So strata writes the mask itself, so that no record keeps a field of the schema
with the format `password` in clear. Strata does not depend on the mask of
Palette, also for a published version. It writes the mask over the values of
each pack that a record holds:

- the published template and the draft of a profile, and the answer of
  `packs/manifests`;
- the templates of a cluster, of an edge host, and of a cluster group, and the
  pack manifests of each profile that they hold;
- the templates of the update that waits for a cluster, which
  `cluster:<cluster>@pending` reads;
- the packs of a candidate, and the answer of `packs/manifests` that strata
  makes for it. The values of a candidate come from the file of a user. So a
  value of the format `password` can be in clear under each key.

The record of a pack of a registry, `pack:<name>@<version>`, gets no mask by
the schema. Its values are the defaults that the registry publishes, and not a
value of a user. Strata still writes `********` over each value whose key names
a password: see [A key that names a password](#a-key-that-names-a-password).

Strata reads the schema of each pack with `GET /v1/packs/{uid}`. That answer
gives `packValues[].schema[]`, with the `name` of each value, such as
`charts.kube-prometheus-stack.grafana.adminPassword`, and its `format`, such as
`${password}`. Strata writes `********` over each value whose format is
`password`, with the rules of Palette. It does this before it makes the record,
and before `--raw-dir` saves the answers. So a record holds `********`, and not
the secret, also under a key that names no password.

One command reads the schema of a pack one time, and uses it for each profile,
each cluster, and each candidate that holds the pack. A progress note names
each pack that it reads:
`reading the schema of pack <uid> to find its password fields`. A record from
`--from-raw` reads no schema. A directory that `--raw-dir` saved holds the mask
already.

A value that holds `********` already keeps its text. So the values of a pack
that Palette masks do not change, and the root of the record does not change
either. A profile record and a cluster record of one pack hold the mask at the
same path. So `verify` and `compare` show no change there. A candidate holds
the mask at the same path as the version that it publishes, so the two have one
root.

Strata changes only the line of each secret, so the rest of the values text
stays. When a value takes more than one line, strata writes the values again
from the parsed YAML, with no comments. The layout does not change the digest
of the values. A masked draft has the values digest of the same version that
Palette masks after the publish. Such a write loses each alias. So the read
also writes the masks of a record over these values: see
[An alias of a masked value](#an-alias-of-a-masked-value).

Strata reads the values of a pack as the canonical form reads them. So the
mask covers a value with a tag, a value beside an integer of 65 to 128 bits,
and each document of the values. A key with a tag is its text. When two keys of
a map differ only in a tag, such as `!custom token` and `token`, the mask covers
each value. A merge key `<<` gives a map the entries of the maps under it, so
the mask covers a field in such a map too.

When a pack has a password field, and the parser cannot read its values, strata
cannot find each secret in them. Then the read gives `serialize`, which names
the pack and its template, such as `the values of the published pack grafana`.
For a pack of a cluster, it names the template `applied`. Strata writes no
record, and `--raw-dir` saves no file. See
[Values that the parser cannot read](../hashes.md#values-that-the-parser-cannot-read).

When Palette no longer has a pack, `GET /v1/packs/{uid}` answers HTTP 404.
Palette has no schema for the pack, so it masks nothing, and strata masks no
field of a schema. It still masks each key that names a password: see
[A key that names a password](#a-key-that-names-a-password). Each other failure
of that read stops the record, so that strata never writes a secret that it
could not check.

### A key that names a password

Palette masks a value only when the schema of its pack gives the value the
format `password`. The values of a pack can also hold a password under a key
that no schema marks. So strata writes `********` over each value whose key
names a password, with the rule of a cluster group. A key names a password when
it ends with `password`, in capitals or not, such as `adminPassword`. See
[The config that a cluster group gives](../../reference/cases/snapshot.md#the-config-that-a-cluster-group-gives).

Strata writes this mask over the values of each pack of a published version, of
a draft, and of a cluster. Each record and each answer that `--raw-dir` saves
hold the mask. Strata reads the values as the canonical form reads them, at each
depth and in each document. It changes only the line of each password, and
writes the values again only when it cannot change one line. The params of a
pack get the same mask, such as the properties of a tier of an app profile.

Strata does not mask an empty value, a map, a list, or a value that holds a
variable. It does not mask a value that holds a user macro,
`{{.spectro.macro.NAME}}`, either. The name of a macro is no secret, and
`snapshot --macros` keeps the digest of its value: see
[A macro value changes](../../use-cases/macros.md).

The root covers the mask and not the password, as for a mask of Palette. So the
root of a version whose values hold such a key in clear changes in release
0.40.0: see
[Release 0.40.0](../../reference/compatibility.md#release-0400-changes-that-need-action).
A masked draft still has the values digest of the same version after the
publish.

When the parser cannot read the values of a pack, strata cannot find each
password in them. Values whose text holds `password`, in capitals or not, can
hold one. So can values with a backslash, because a backslash can write a
letter of a key in double quotes. So can values that can hold the tag of binary
data: see [The tag of binary data](#the-tag-of-binary-data). Then a record
gives `serialize`, which names the pack, and `--raw-dir` saves no file. Other
such values stay as they are, with `valuesParseError`.

A mask is no value of the cluster. So a question to Palette sends the values of
the cluster in place of the mask, when it can: see
[A password of a pack](../../reference/cases/compare.md#a-password-of-a-pack).

### A Secret in the content of a manifest

The content of a manifest holds Kubernetes objects. A Secret holds its values in
`data`, in base64, and in `stringData`, as text. Palette serves the content as
the profile holds it, with no mask: see
[What the source of Palette says](limits.md#what-the-source-of-palette-says).
So strata writes `********` over each value of `data` and `stringData` of each
Secret.

A Secret is a map whose `kind` is `Secret`, in each document and at each depth,
such as an item of a `List`. The mask goes into a map or a list under the two
fields. As for a pack, strata does not mask an empty value, or a value that
holds a variable or a user macro. Strata changes only the line of each value,
and writes the content again only when it cannot change one line.

Kubernetes reads a manifest with go-yaml, which applies a merge key `<<`. A map
gets each entry of the map under its merge key, or of each map of a list under
it. So a Secret can get its `kind`, `data`, or `stringData` from a merged map,
at each depth. Strata reads each merged map too. When a map and a merged map
both have a `kind`, the readers of YAML do not all give the same one. So strata
masks the map when one of them is `Secret`.

A value of a Secret can also be at an anchor or at an alias outside of the
Secret. Strata masks such a copy too: see
[An alias of a masked value](#an-alias-of-a-masked-value).

Strata writes this mask over each manifest of a published version, of a draft,
and of a cluster. The manifests of an edge host, of a cluster group, of a tier
of an app profile, and of a candidate get it too. Each record and each answer
that `--raw-dir` saves hold the mask.

The digest of a manifest is a digest of its content. So strata also writes
`********` over each field that holds the digest of the content of a manifest
whose content the mask changed. This holds for the record, the answer of
`packs/manifests`, and the answer of the route of each manifest. It holds for
the reference to the manifest in the pack of each template too. It holds for a
published version, a draft, a cluster, an edge host, and a cluster group.

The saved notifications and the saved repave of a cluster name a manifest with
no content. So strata writes `********` over each digest of a manifest in them:
see [The saved answers of Palette](../../reference/cases/snapshot.md#the-saved-answers-of-palette).

The root covers the mask and not the value, as for a password of a pack. So a
new value of a Secret is no change of its manifest in a record, and the root
does not move. See
[What the root does not cover](../hashes.md#what-the-root-does-not-cover).
`same-release`, `compare`, and `verify` name the path of each masked value
under its manifest, such as `manifests[name=db].stringData.token`. The
root of a version whose manifests hold such a value changes in release 0.40.0:
see
[Release 0.40.0](../../reference/compatibility.md#release-0400-changes-that-need-action).

When the parser cannot read the content of a manifest, strata cannot find each
Secret in it. Content whose text holds `Secret` or a backslash can hold one.
So can content that can hold the tag of binary data: see
[The tag of binary data](#the-tag-of-binary-data).
Then a record gives `serialize`, which names the manifest, and `--raw-dir` saves
no file. Other such content stays as it is, with `contentParseError`.

`snapshot --validate` and `behind` send the content of each manifest of the
record, with the mask. The mask is a string in quotes, so the content stays
YAML for the check of the
[validate routes](validate-routes.md#post-v1clusterprofilesvalidatepacks).

### The console address of a pack of virtual machines

The packs `virtual-machine-orchestrator`, its older name `spectro-vm-dashboard`,
and `vm-migration-assistant` have a console. The console forwards to the
address in the value `charts.<pack>.appConfig.clusterInfo.consoleBaseAddress`,
where `<pack>` is the name of the pack. The address names the console of one
cluster. Its schema format is not `password`, so Palette serves it in clear in
the packs of a profile and of a cluster. The code of Palette shows it, and the
check `vmo-clear` of [repave.sh](../../development/live-runs.md#repavesh) reads
it on a cluster.

Strata keeps the address as a secret, as it keeps the password of a pack. A
record often goes into a repository, and the address tells each reader where
the console of the cluster is. So strata writes `********` over the value, with
the rules of a password. It writes no mask over an empty value, or over a value
that holds a variable. It changes only the line of the value.

Each record of a profile, of a draft, of a cluster, and of a candidate holds the
mask. So does each answer that `--raw-dir` saves. When the parser cannot read
the values of such a pack, a record gives `serialize`, which names the pack, and
`--raw-dir` saves no file.

The root covers the mask, so a change of the address alone does not move the
root. `same-release`, `compare`, and `verify` name the path as a masked value.
A record that an older release wrote holds the address, and it has another
root: see
[Release 0.34.0](../../reference/compatibility.md#release-0340-changes-that-need-action).
`compare --repave` sends the address of the cluster in place of the mask: see
[Ask Palette if the change repaves](../../reference/cases/compare.md#the-console-address-of-a-pack-of-virtual-machines).

### An alias of a masked value

An anchor, `&name`, gives a node of YAML a name, and an alias, `*name`, is a
copy of that node. The parser of strata gives each copy as a node of its own,
and so does the parser of Kubernetes and of Helm. So when a mask covers a value
at an alias, its anchor keeps the value in clear, and the reverse.

So in a document that can hold an alias, strata writes `********` over each
scalar that is the same as a masked value. A document can hold an alias when
its text has a `*` at the start of a node. This holds for each mask of this
page, and for the mask of a cluster group. Strata does not know if an equal
value is a copy, so it masks each one.

A mask can write the values again from the parsed YAML, which holds no alias.
So when a second mask reads that text, strata finds the copies of its values in
the text as Palette gives it. The read of a profile or a cluster masks each
field of the schema, and a record masks the values again. So the read also
writes the masks of a record over the values of such a pack. They are the mask
of each key that names a password, and the mask of the console address.

Strata cannot write the mask over a key. So a key that is the same as a masked
value gives `serialize`, which names the pack or the manifest. Strata then
writes no record, and `--raw-dir` saves no file. Strata also writes the values
again from the parsed YAML to mask a copy, and it cannot write a key that is a
map. So such values give `serialize` too.

The root covers the mask, so the root of a version whose values hold such a
copy changes in release 0.40.0: see
[Release 0.40.0](../../reference/compatibility.md#release-0400-changes-that-need-action).

### The tag of binary data

The tag `!!binary` marks a scalar of YAML as binary data in base64. go-yaml
reads such a scalar as the text of its base64, and Kubernetes and Helm read
YAML with go-yaml. So a key with the tag can name a password, and a `kind` with
the tag can be `Secret`. The parser of strata reads the base64 text, and gives
no tag. So strata cannot find such a key or such a `kind`.

So each mask that reads keys refuses a text that can hold the tag. They are the
masks of the values of a pack and of a cluster group, and of the content of a
manifest.

Strata also refuses the tag on a value, such as `config: !!binary aGk=`. The
parser gives no tag, so strata cannot find the node that has it. This is a
trade-off. A second parser can give each tag, but it must also read each key as
go-yaml reads it. Where the two parsers read a text in two ways, a password
under a key with the tag can stay in clear. So strata reads a text with one
parser, and refuses each text that can hold the tag.

Kubernetes reads each value of `data` of a Secret, and of `binaryData` of a
ConfigMap, as base64 text with no tag. So such a manifest gives a record.

Strata reads each tag token as YAML reads it. A tag token starts with `!` at
the start of a line, or after a bound of a token. A bound is a blank, a byte
order mark, a quote, `,`, `[`, `]`, `{`, `}`, `?`, or `:`. A tag token stops at
the next bound, or at the end of the line. A line ends at each line break of
go-yaml: a line feed, a carriage return, NEL, LS, or PS. A text can hold the tag
when it holds one of these:

- a tag token whose escapes decode to the tag of binary data, `!!binary`. An
  escape is a `%` and two hex digits, in capitals or not. It writes one
  character of the tag, such as `%61` for `a`. The token `!!binary` has no
  escape;
- a verbatim tag token, which starts with `!<`;
- a `%TAG` directive at the start of a line. go-yaml skips a byte order mark
  at the start of a line, so a directive after a byte order mark counts too.

So a `!!` in a comment and a `%` in a value, such as `25%`, do not stop a
record. A tag token whose escapes decode to another tag does not stop it
either, such as a password `"!Qaz%123"`. A `%` that is not the start of an
escape gives no tag: the parser refuses such a tag itself. A comment that holds
a tag token of the list stops a record.

A record of such a text gives `serialize`, which names the pack, the manifest,
or the values of the cluster group. `--raw-dir` and `save_dir` save no file. A
release before 0.40.0 recorded such a text: see
[Release 0.40.0](../../reference/compatibility.md#release-0400-changes-that-need-action).

## The export of a version

Palette writes a profile version as one file: the export
([Export and import](https://docs.spectrocloud.com/profiles/cluster-profiles/export-import-cluster-profile/)).
`GET /v1/clusterprofiles/{uid}/export?format=yaml` gives it in YAML, and
`format=json` in JSON. The file holds:

- `metadata`: `name`, `description`, and `labels`.
- `spec.version`.
- `spec.template`: `type`, `cloudType`, and `packs[]`. Each pack has `name`,
  `type`, `layer`, `version`, `tag`, `values`, `manifests[]` with `name` and
  `content`, and `registry.metadata`: `uid`, `name`, `kind`, `isPrivate`,
  `providerType`, and `isSyncSupported`.
- `spec.variables[]`: each variable, with an `order`.

Palette omits values that are empty, and a pack with no manifest has no
`manifests`. A manifest pack has a `registry.metadata` with an empty `uid` and
an empty `name`. The file has no pack uid, no digest, and no `params`.

Palette sends the file only to a request that accepts a file, such as
`Accept: application/octet-stream`. To a request with `Accept:
application/json`, it answers HTTP 200 with `{"Reader":{}}`. Palette can refuse
an export that follows another one at once. It answers HTTP 429, with the code
`TooManyRequests` and the message "only 1 request in 10 seconds is allowed". It
does not refuse each such export. Wait 10 seconds between two exports.

`snapshot --from-candidate` reads the file as a candidate: see
[A profile export of Palette](../../reference/candidate-file.md#a-profile-export-of-palette).
The record of the export of a version has the root of that version, in YAML
and in JSON. A version with a manifest pack differs only by the pack uid
that Palette mints, as for each candidate with a manifest layer.
[export.sh](../../development/live-runs.md#exportsh) shows each fact of this
section.

## The download of a version

`GET /v1/clusterprofiles/{uid}/spc/download` gives the published content of a
profile version as one file: a tar archive that gzip compresses. At each
request, Palette downloads each pack of the version from its registry. It puts
the archive of each pack in the file. `same-release --allow renumber` reads the
file: see
[A release under new version numbers](../../commands/same-release.md#a-release-under-new-version-numbers).

Each path of the file starts with the uid of the version:

```text
<uid>/metadata.json
<uid>/spc.json
<uid>/profiles/<uid>/packs-metadata.json
<uid>/profiles/<uid>/packs/<name>/<name>-<version>.tar.gz
<uid>/profiles/<uid>/packs/<name>/manifests/<manifest>.yaml
```

- `metadata.json` names the list of the packs in `profiles[].packsMetaFilePath`.
- The list holds `packs`, with an entry for each pack by its name. An entry has
  `name`, `version`, `type`, `isRegistryPrivate`, and `filePath`. `filePath` is
  the path of the archive of the pack from the folder of the list. Each manifest
  of a pack has an entry too, with `manifestName`.
- The archive of a pack is a tar archive that gzip compresses, with one top
  folder. For a pack of a pack registry, the folder has the name of the pack
  and the first 12 hex digits of its digest. For a pack of an OCI registry of
  packs, the folder has the name and the version of the pack. The archive
  holds `pack.json`, `values.yaml`, and the other files of the build.
  `pack.json` names the version of the build.
- A pack of a Helm registry that is not private is a chart. Its archive is the
  file that the registry serves, `<name>-<version>.tgz`. The top folder has the
  name of the chart. The archive holds `Chart.yaml` and the other files of the
  chart, and no `pack.json`. The line `version` of `Chart.yaml` names the
  version of the chart.
- `spc.json` and the manifests hold the content with the value of each macro.
  Strata reads the two lists and the archives of the packs, and no other file.

The file of a pack can be no archive. When the host of a chart refuses the
file, the download holds the error answer of the host in place of the chart.
The answer has the name of the chart, the list names it as a chart, and the
route answers HTTP 200. A live run shows it for the chart `nginx` 25.1.5 of the
public registry Bitnami. The file is an XML error of 263 bytes, with the code
`AccessDenied`.

Strata reads each other pack of such a download. It gives the pack no archive
and a reason: see
[A download that holds no archive](../../reference/cases/same-release.md#a-download-that-holds-no-archive).

The file holds no archive for these packs:

- A pack of a pack registry or of a Helm registry that is private. Its entry
  has `isRegistryPrivate` true, and an empty `filePath`.
- A pack of an OCI registry of Helm charts or of Zarf packages. Its entry has
  an empty `filePath`.
- A manifest pack. The list names only its manifests.

A pack of an OCI registry of packs has an archive, also when the registry is
private.

When Palette cannot find the registry of a pack, it refuses the whole
download. Strata then stops with the error `api`.

Palette sends the file only to a request that accepts a file, such as
`Accept: application/octet-stream`. To a request with `Accept:
application/json`, it answers HTTP 200 with `{"Reader":{}}`, as for the
export. The route reads the version by its uid, in the project of the request.

Palette takes one download of a version in 10 seconds. It refuses the next
with HTTP 429, the code `TooManyRequests`, and the message "Too Many Requests,
only 1 request in 10 seconds is allowed". After such a refusal, strata waits 10
seconds before the next download of the version. A live run shows that Palette
does not refuse each such download. Stage 4 of
[export.sh](../../development/live-runs.md#exportsh) checks the facts of this
section.

## The audit log

Palette logs each write to a profile, an app profile, a cluster, an edge host,
and a cluster group.
`GET /v1/audits?resourceKind=<kind>&resourceUid=<uid>&startTime=<time>` lists
the writes to one resource since a time, newest first, at most 100 on a page.
`listmeta.continue` names the next page, and is empty on the last one. Each
kind of object has its own kind in the log: `clusterprofile`, `appprofile`,
`spectrocluster`, `edgehost`, and `clustergroup`. A query with the uid of an
object and another kind finds no entry.

Each entry gives these fields:

- The time.
- The action: `create`, `update`, `delete`, `activity`, or `action`.
- The actor: a user, with a name and a uid, or a Palette service, with a name.
- `resource`: the kind, the name, and the uid of the object.

Some entries also give `contentMsg`, a summary of the change, and `userMsg`, a
note that a person adds with `PATCH /v1/audits/{uid}/userMsg`. The API gives
each entry a uid, and no request id.
[`verify --who`](../../commands/verify.md#who-changed-it) reads this log. The
log is also a page of the console, a CSV download, and a stream to an external
store
([Audit logs](https://docs.spectrocloud.com/audit-logs/),
[the API](https://docs.spectrocloud.com/api/v1/v-1-audits-list/)).

A virtual cluster has its create and its delete under the kind
`virtualCluster`. A query with `spectrocluster` and the uid of the virtual
cluster does not find them. A query with the uid alone, and no `resourceKind`,
finds the entries of each kind. The API reference gives 50 as the largest
`limit`, but Palette serves 100. A `limit` above 100 answers `500` with the
code `InvalidLimit`.

An edit in place through the API is a `PUT` of the version and then its
publish. It gives one entry. The entry is an `update` by the user who owns the
key, with a summary that names the manifest that changed.

The API does not return the content of the change. A summary names what
changed, such as the packs whose values changed, and not the values. The record
holds the content.

A floating tag that moves is logged too. When a profile pins a pack under
`1.0.x` and the registry gets `1.0.2`, the sync that reads it gives the profile
two entries:

- An `update` by the Palette service `system` with no summary.
- An entry whose summary names the pack and both versions, such as
  `version is updated 1.0.1 > 1.0.2`.

No person is in either entry.

A published version that follows a push again of a pack gets one entry. The
entry is an `update` by the Palette service `system`. Its summary names the
pack, its version, and its layer, such as
`strata-live-pack 1.0.0 layer is updated`.

A cluster that accepts an update through the API gets one entry. The entry is an
`update` by the user who sent the `PUT`. Its summary names the uid of the
profile and the manifest that changed. The entry names who accepted the update.
The edit of the profile before it is an entry of the profile.

A version bump that overwrites the version that a cluster runs is a write to
the profile, and not to the cluster. The log of the cluster does not name it.

Each document of an object gives the time of its last change,
`metadata.lastModifiedTimestamp`. The time costs no request more than the
document. The pack listing gives the same field, but there it is the create
time of the pack: see
[What a registry answers about a pack](./packs.md#what-a-registry-answers-about-a-pack).

## Version bumps

A version bump behaves differently with the provider's
`immutable-clusterprofiles` flag:

| Result | Flag off | Flag on |
| --- | --- | --- |
| The uid | Keeps the uid, which names the new version. | The new version is a clone under a new uid. The old version stays under the old uid. |
| `verify` of the old record | Reports it overwritten by the new version. | Reports the edit in place, and nothing overwritten. |
| The clusters | Keep their copies, which name the old version, and stay consumers of the uid. | Keep their copies, which match what the old uid holds, and stay consumers of the old uid. |

The clone copies the content exactly. The values, the manifests, and the
variables of a flag-on bump equal those of a flag-off bump from the same
configuration.

A version is a semantic version. The public documentation says that the
console writes a short form and a lowercase `v` prefix as the full version.
For example, `1.2` becomes `1.2.0`, and `v1.2.3` becomes `1.2.3`
([Version a cluster profile](https://docs.spectrocloud.com/profiles/cluster-profiles/modify-cluster-profiles/version-cluster-profile/)).

A version published through the API, as the provider does, keeps the string
that the request sent. Palette lists `1.2` as `1.2`, and `v1.2.3` as `v1.2.3`.
So two versions can name one number in two ways. A ref names the string that
Palette lists.

With the flag on, set `skip_destroy` on each profile **before** the first bump.
A flag-on bump replaces the profile resource. The provider deletes the replaced
version with the `skip_destroy` value already in its state, not the new value.
A live run of provider 0.30.1 shows it, and the code of 0.30.9 does the same.
Without it, the bump asks Palette to delete the version that a cluster runs.

Each version in a state of its own is the other way to keep a version, with no
flag. A new version is a new resource with a uid of its own, and the state of
the version before it plans no change. A change of the content in the state of
an old version, at the same number, plans an update in place of the published
version.

A destroy of that state asks Palette to delete the version. Palette refuses it
while a cluster uses the version. The provider reports the refusal, and the
version stays. See
[A version bump overwrites a version](../../use-cases/overwritten.md#what-to-do).

## The order of versions

Palette orders the versions of a profile and of a pack by semantic version. A
version that parses has an optional `v`, one to three numbers, an optional
pre-release after `-`, and optional build data after `+`.

A version that does not parse reads as the first three numbers that it holds
with dots between them, at any place. Palette ignores the rest of the text,
also a pre-release after the numbers. So `1.1.8.develop` reads as `1.1.8`, and
`10.4.0.1` reads as `10.4.0`. Palette gives no order to two versions that read
as one. A text with no three numbers, such as `1.2.develop` or `LTS__24.x`,
holds no version for Palette. A compare with such a text fails with
`VersionParseFailure`.

The create of a profile version refuses a version that does not parse, with
`VersionParseFailure`: see
[The validate routes](./validate-routes.md#get-v1clusterprofilesvalidatename).
So such a profile version comes from before that rule. A registry can still
list a pack version of that form.

These rules come from the code of Palette. No run makes such a profile version,
because Palette refuses the create. Strata reads the same numbers, and the
numbers decide first. Where Palette gives no order or reads no version, strata
follows the order of the Rust crate `versions` 8.0.1: see
[the rule of `@latest`](../../reference/refs.md#rules).

## Drafts

A profile version has two templates: `spec.published` and `spec.draft`. An
edit of a published version through the API has two steps. The live example
does both:

1. `PUT /v1/clusterprofiles/{uid}` writes the packs, the values, and the
   manifests of the request to the draft. The published template stays.
2. `PATCH /v1/clusterprofiles/{uid}/publish` makes the draft the published
   template, and empties the draft. The version keeps its uid and its number.

Between the two steps, the draft waits. A person who edits a version in the
console, and a pipeline that updates and publishes in two steps, make a draft
that waits. A cluster runs the published template, and a new cluster gets the
published template too.

Palette serves the two templates as follows:

- The profile document gives both templates. Palette masks a secret only in
  the published template. Palette gives no `status.hasDraft`. A version has a
  draft when `spec.draft.packs` holds a pack.
- A create with no publish makes a version that nobody published. Its document
  gives the packs in `spec.draft`, no pack in `spec.published`, and
  `status.isPublished` false. A published version gives `status.isPublished`
  true, also while a draft waits. The profile listing names a version that
  nobody published, with the cloud type of its draft. A live run shows these
  rules: see [draft.sh](../../development/live-runs.md#draftsh).
- A manifest is one object, with a published content and a draft content. The
  `PUT` writes the draft content of each manifest that it names by uid, and
  the published content stays. A manifest that the `PUT` adds has a draft
  content only.
- `GET /v1/clusterprofiles/{uid}/packs/manifests` lists the packs of the draft
  when there is a draft, with the values of the draft. For each manifest, it
  gives the published content. So while a draft waits, this answer holds the
  content of neither template. A manifest that the draft adds has an empty
  content in it. Each manifest of a version that was never published has an
  empty content in it too.
- The `PUT` writes the name and the version of its body to the profile at
  once, and not to the draft. It refuses a name and a version that another
  profile of the same project has, with HTTP 409 and
  `ClusterProfileAlreadyExists`. For a profile of the tenant, it compares the
  profiles of the tenant. The compare of the names ignores the case. The code
  of Palette shows these facts. No live check tests them, because no check
  changes the name or the version of a lab profile.
- The answer of `packs/manifests` has two names. Its `metadata` is the
  metadata of the profile, so its `metadata.name` is the name of the profile.
  Each pack summary takes its `metadata.name` and its `spec.name` from its pin.
  So while a draft waits, the profile and the answer have the new name. The
  code of Palette shows these facts, and the check `route-names` of
  [draft.sh](../../development/live-runs.md#draftsh) shows the two names.
- `GET /v1/clusterprofiles/{uid}/packs/{packName}/manifests/{manifestUid}`
  gives one manifest with `spec.draft.content` and `spec.published.content`.
  A draft content is empty when the draft did not change the manifest.
- The publish writes the draft content of each changed manifest over its
  published content, and empties the draft content.

What strata does with this:

- A record of a version reads the published template. When the version has a
  draft, strata reads each manifest by its uid, and takes its published
  content. When the version was never published, the record reads the draft.
- `list --detail` reads the draft of a version that nobody published, and marks
  its row `draft`. See [strata list](../../reference/cases/list.md#a-version-that-nobody-published).
- `<ref>@draft` records the draft: the values of the draft, and the draft
  content of each manifest that the draft changed. A version with no draft is
  the error `no-draft`. See [Refs](../../reference/refs.md).
- Strata reads the variables of the version from
  `GET /v1/clusterprofiles/{uid}/variables` for both templates.
- `verify` of a record of the draft compares it with the published version.
  After the publish, the record verifies:
  `OK: published version aws-stack@1.1.1 holds the draft recorded <time>`.

[`draft.sh`](../../development/live-runs.md#draftsh) checks these facts on the
live tenant. The use case is
[Review a draft before its publish](../../use-cases/draft.md).

## The scope of a version

A profile version is of one project, of the tenant, or of the system. The
profile document gives the scope in `metadata.annotations.scope`: `project`,
`tenant`, or `system`.

The profile listing of a project holds the profiles of the project and the
profiles of the tenant. The listing gives each version its name, its uid, its
version, and its cloud type, and not its scope. So a tenant profile and a
project profile with one name and one version are two rows that differ in the
uid alone. At tenant scope, the listing holds the profiles of the tenant.

The profile search, `POST /v1/dashboard/clusterprofiles`, takes the filter
`scope`. It answers one item for each profile name of that scope, with the uid
of each version in `specSummary.versions[]`. Palette gives at most 50 names on
a page, and `listmeta.count` gives the number of names. In a project, the
search with the filter `tenant` names the tenant versions that the listing
holds. `list` asks the search for the versions of each scope that the listing
holds beside its own. Each other version gets the scope of the listing.

[`scope.sh`](../../development/live-runs.md#scopesh) shows these facts on the
live tenant. It makes a tenant profile with the name and the version of a
project profile:

- `annotation-tenant` and `annotation-project`: the document of each version
  gives its scope, `tenant` or `project`.
- `listing-both`: the profile listing of the project gives the two versions.
- `search-tenant`: the search with the filter `tenant` names the tenant uid,
  and not the project uid.
- `list-scope` and `tenant-list`: `list` gives the tenant version the scope
  `tenant`, in the project and at tenant scope.

The command page is
[A profile of the tenant](../../reference/cases/list.md#a-profile-of-the-tenant).

## The versions of a profile

`GET /v1/clusterprofiles/{uid}` gives the published versions of the profile in
`spec.versions[]`, each with `uid` and `version`. Palette selects them:

- They have the name of the version. The compare of the names ignores the case.
- They are in the scope of the version. For a profile of a project, they are in
  the same project. For a profile of the tenant, they are at tenant scope. So a
  version of another project, or of the other scope, is not in the list.
- A version that nobody published is not in the list, and a deleted version is
  not either.
- The list has no order, and no mark of the latest version.

The list gives no time. The document of each version gives
`metadata.creationTimestamp`, the time of its create. Palette gives no time of
the publish.

No route and no status of a cluster says that a newer version of a profile
exists. The document of a cluster names the version of each profile that it
runs. The notifications of a cluster come from an edit of a version that the
cluster runs, and from a change of a pack. A new version has a
new uid that no cluster runs, so its publish notifies no cluster.

No route names the profile versions that pin a version of a pack. Each entry of
`spec.versions[]` gives only `uid` and `version`, and the filter of the profile
search takes no pack. The template of a version, with the name and the version of
each pack, is in the document of that version alone.

The code of Palette shows these facts. A live run shows two of them. The checks
`versions-tenant` and `versions-project` of
[scope.sh](../../development/live-runs.md#scopesh) show the scope. The check
`behind-profile-names` of [loop.sh](../../development/live-runs.md#loopsh)
shows a new version of the same project. The compare of the names and the
deleted versions have no live check. The command page is
[Newer versions of a profile](../../commands/behind.md#newer-versions-of-a-profile).

`GET /v1/clusterprofiles/{uid}` answers HTTP `404` with the code
`ResourceNotFound` for a uid that no profile has. A text that is no uid, such
as the name `aws-stack`, gets the same answer. So after that 404, strata reads
the listing for a profile of that name: see
[A name with no version](../../reference/refs.md#a-name-with-no-version). The
code of Palette shows the answer to a name, and no live check asks for one yet.

## The lock of a cluster template

A cluster template links profile versions and a maintenance policy, and applies
them to the clusters attached to it
([Cluster templates](https://docs.spectrocloud.com/cluster-templates/)). The
public documentation says that a linked version is immutable. A live run shows
what the lock covers:

| Request | Answer |
| --- | --- |
| An edit in place of a version that a template links, through the API: a `PUT` of the whole version | Refused: `ClusterProfileUpdateValidationFailure`, "cluster profile is associated with 1 cluster templates (`<uid>`) and cannot be modified". The version verifies. |
| The same kind of edit through the route of one manifest: `PUT /v1/clusterprofiles/<uid>/packs/<pack>/manifests/<manifest uid>`, then the publish | Accepted. The linked version changes, and a record from before reports `DRIFT`. |
| A cluster outside the template, built with a linked version | Refused: `ClusterCreateWithTemplateProfileForbidden`, "Cluster creation is not allowed as profile ... is already attached to one or more cluster templates". |
| The same edit, after the template is removed | Accepted. A record from before reports `DRIFT`. |

So the lock belongs to the template, and it covers the route of the whole
version: the `PUT` of the whole version checks it. In the code of Palette,
the routes of one pack and of one manifest do not check it. The live run
changes a linked version through the route of one manifest. `verify` finds an
edit through such a route.

The lock holds against a new cluster. Palette refuses each cluster outside the
template that uses a linked version. A cluster that runs a linked version is a
cluster the template applies. A record of a linked version keeps no template,
and has the root from before the link. Palette shows the templates, and
`strata consumers` counts them. See
[The cluster templates of a version](../../reference/cases/snapshot.md#the-cluster-templates-of-a-version).

The template also takes the repave question of its clusters. A live run shows
the first three facts of this list: see
[template.sh](../../development/live-runs.md#templatesh). The other facts come
from the code of Palette, and no live run checks them:

- The cluster document names the template in `spec.clusterTemplate`, with
  `uid` and `projectUid`. The checks `in-template-doc` and `in-template-names`
  read the `uid`.
- `POST /v1/spectroclusters/<uid>/validate/repave` compares nothing for such a
  cluster. The answer is `200` with `isRepaveRequired: false` and no reason:
  the same answer as a change that does not repave. The checks `cluster-route`
  and `cluster-route-says` show it.
- `POST /v1/spectroclusters/clusterTemplates/<uid>/validate/repave` answers
  for the template. The body is `profiles[]`, each with a `uid` only, and
  `isUpgradeNow`. The checks `template-route`, `template-route-names`,
  `template-route-says`, and `template-route-json` show the answer. For the
  same move as the route of the cluster, Palette says repave:
  `PackValuesUpdated` for `kubernetes` and `kubeadmconfig.postKubeadmCommands`.
- Palette asks the question of one cluster of the template, with the profiles
  of the body as the target. A profile that the cluster runs keeps its copy,
  and a new uid takes its published packs. Palette takes that cluster from a
  map, in no fixed order. So two requests can ask two different clusters of
  the template, and the cluster that `compare` names can be a different one.
- With `isUpgradeNow: true`, Palette uses the profiles of the template, not
  the profiles of the body. It asks one cluster that waits for the update of
  the template, or that failed it.
- A template with no cluster gets `isRepaveRequired: false` and no reason.

`compare --repave` sends the route of the template for such a cluster: see
[A cluster in a cluster template](../../commands/compare/repave.md#a-cluster-in-a-cluster-template).

## A cluster in a cluster template needs a time zone

Palette refuses the create of a cluster in a cluster template when the request
gives no time zone. The refusal is `ShouldNotBeEmpty`. Its message is
"Parameter 'timezone' should not be empty", and its data is
`{"name":"timezone"}`. A cluster outside a template needs no time zone: Palette
gives it `Etc/UTC`.

The attribute `cluster_timezone` of the provider gives the time zone, as a name
of the IANA time zone database, such as `America/Chicago`. The live example
sets it for the cluster that `cluster_in_template` builds. Step 4 of
[template.sh](../../development/live-runs.md#templatesh) stops at the apply
when the cluster has no time zone.

## What the create of a version checks

Palette refuses a profile version at the create when it breaks a rule. Some
rules are on the values and the packs:

- the YAML of the values and the manifests,
- the limit of 200 packs and 200 manifests,
- a disabled pack,
- the dependencies of each pack.

`POST /v1/clusterprofiles/validate/packs` checks these rules and writes nothing:
see [The validate routes](./validate-routes.md#post-v1clusterprofilesvalidatepacks).

Two more routes check rules of the create and write nothing.
`GET /v1/clusterprofiles/validate/name` checks the name and the version.
`POST /v1/clusterprofiles/import/validate` checks the names of the packs and
the manifests, a repeat of each, and a disabled pack. A live run shows each
refusal: see
[The validate routes](./validate-routes.md#get-v1clusterprofilesvalidatename).
`snapshot --from-candidate --validate` asks the three routes.

The create also checks rules that no route checks. These rules come from the
code of Palette, not from a live run. No route that takes a candidate answers
them before the create, so strata fills each gap: see
[The gaps that strata fills](#the-gaps-that-strata-fills).

Strata also keeps the rules that the root needs. At the create, Palette
changes some content with no error. A candidate with that content gives a root
that the published version does not have. A
[manifest layer](../../reference/candidate-file.md#a-manifest-layer) takes the
layer `addon`. A pack from a registry takes
[the layer of the registry](./packs.md#the-layer-of-a-pack). A
[pack from a registry that Palette does not sync](../../reference/candidate-file.md#a-layer-from-a-registry-that-palette-does-not-sync)
gets the pack that Palette makes.

## The gaps that strata fills

Palette checks these rules only at the create of a profile version. No route
that takes a candidate checks them, so a team learns of a fault only at the
create. Strata checks the type and layer rules before any request. The cloud
and tag rules need the registry, so strata checks them after the registry
reads. The refusal is `candidate-invalid`. Its message and its field `code`
give the code that Palette gives at the create:

| Rule | Code |
| --- | --- |
| The type of the profile takes the layer of each pack. An `infra` profile takes `os`, `k8s`, `cni`, and `csi`. A `cluster` profile takes each layer. Each other type takes `addon`, `cni`, and `csi`. | `ClusterProfilePackNotAllowed` |
| A `cluster` or `infra` profile has an `os`, a `k8s`, a `cni`, and a `csi` layer. On the cloud `edge-native`, it needs no `csi` layer. | `ErrPackCoreLayersMissing` |
| Each pack supports the cloud of the profile: see [A pack that supports a cloud](./packs.md#a-pack-that-supports-a-cloud). | `PackNotSupported` |
| Palette makes a pack for a registry that it does not sync. The tag of that pack is a semantic version, or holds three numbers with dots between them. | `InvalidPackVersion` |

The layer of a pack comes from the pack in its registry, and not from the
profile: see [The layer of a pack](./packs.md#the-layer-of-a-pack). So the
rules of the type and of the core layers use the layer that the registry
gives. Strata checks them again after it reads the registry. The pack that
Palette makes for a registry that it does not sync has the layer `addon` and no
cloud type.

Palette is the owner of each rule. When a route of Palette answers a rule
before the create, strata removes its check and asks that route. The review at
the end of each wave reads this list.

The name route and the import validate route answer four rules of the create.
These are the version, a pack twice, the name of a manifest, and a manifest
twice. So strata does not check them, and `--validate` asks Palette. With no
`--validate`, a candidate that breaks one of them gives a record.

Strata does not copy the rules that the validate route checks: see
[Checks before any request](../../reference/candidate-file.md#checks-before-any-request).

### A newer version of a profile

No route of Palette says that a newer version of a profile exists: see
[The versions of a profile](#the-versions-of-a-profile). So `behind` makes the
check. It reads the published versions that Palette lists for the profile, and it
does not copy the rule of the name and the scope. Palette gives them in no order,
so strata orders them, as it orders the versions of a pack: see
[The order of versions](#the-order-of-versions). A pre-release is a newer version
only of a pre-release, or with `--pre-release`.

Palette is the owner of the rule. When a route or a status of Palette names the
newer versions of a profile, strata removes its order and reads that answer.

The same holds for the newer profile version that carries a newer pack. No route
names the profile versions that pin a version of a pack. So `behind` reads the
template of each newer version of a profile version that holds a pin that is
behind. It compares the version of the pack with the order of the pins. See
[The newer profile version that carries a newer pack](../../commands/behind.md#the-newer-profile-version-that-carries-a-newer-pack).
When a route of Palette names the profile versions that pin a pack, strata reads
that answer.

### The checks of an update

No validate route checks two rules of a move: see
[What the update checks](./validate-routes.md#what-the-update-checks). For a
move to another version, a team learns of a fault only at the update, or after
it. So `behind` and
`compare --validate` check each rule for a move, and print a line before the
answer of Palette. `compare` of two versions of one profile checks them too, with
no request:

| Rule | Owner | Code |
| --- | --- | --- |
| One upgrade moves the pack of the `k8s` layer one minor version at most, and not to a higher major version. Strata compares the version of the move with the version of the pin, of the cluster, or of side A of `compare`. | Palette, at the update. Palette also checks it at the `PUT` of a draft and at the publish, for a profile version that a cluster runs: see [Drafts](#drafts). The code of Palette shows it; no live run shows it yet. | `K8sUpgradeNotSupported`, with HTTP 400. The line names the rule and no code, because the upgrade window of a pack can refuse the move first. |
| Each required variable has a value or a default value. The default value of a dropdown variable counts only when it is the label of an option. Palette also accepts a dropdown variable with a default option. Strata names each required variable with no such default that the move adds. | Palette, at the update | `InvalidVariable` |

For a sensitive variable, the variables route gives `********` in place of a
default value that is not empty. See [The variables route](#the-variables-route).
At the update, Palette takes the default value that the profile holds. So strata
reads `********` as a default value at a move, and does not name the variable.

A live run of [masked-default.sh](../../development/live-runs.md#masked-defaultsh)
shows it. The run moves cluster A to such a version with no value for the
variable. Palette takes the update with HTTP 204, and does not refuse it with
`InvalidVariable`. The ConfigMap inside the cluster then holds the default value
of the profile, and not the mask.

A pack can also declare an upgrade window, such as `kubernetes` of the Public
Repo. The validate routes check the window, and the update refuses a move above
it with `ClusterUpdateValidationFailure`. Strata does not check the window,
because the routes answer it: see
[The rules of the scope](../../boundary.md#the-rules-of-the-scope).
`behind` and `compare --validate` print the answer of the route,
`DependencyPackUpgradeNotSupported`, beside the line of strata. See
[The upgrade dependency](./validate-routes.md#the-upgrade-dependency).

When a route of Palette checks a rule before the update, strata removes its
check and reads the answer of the route. See
[A move that skips a minor version](../../reference/cases/behind.md#a-move-that-skips-a-minor-version)
and [What the route does not check](../../commands/compare/validate.md#what-the-route-does-not-check).

### An event when a published version changes

The rules above are rules of the create. The alerts of the observer cover a gap of
another kind: an event. Palette has alerts for a cluster. Their channels send a
message to a webhook or to an email address, and their one component is
`ClusterHealth`, the health of a cluster. Palette has no component for a published
version that changed, for a moved image, or for a newer version.

So the observer sends such a message when you turn it on. See
[Alerts](../../automation/observer.md#alerts). The observer sends nothing about
health, because Palette owns that. The alerts of the observer are a stopgap. Each kind
of news has an owner and a condition that removes it:

| News | Owner | What removes it |
| --- | --- | --- |
| `drift`, for `published-changed`, `overwritten`, `renamed`, and `gone` | Palette | Palette adds a component for a published version that changed. Strata then removes these four kinds from the news `drift`. |
| `drift`, for `cluster-differs` and `image-id-changed` | Palette | Palette adds an event for a cluster that differs from its release. The event for a published version does not cover these two kinds, because they name the copy of a cluster. |
| `image` | Palette | A route or an event of Palette gives the digest that a pod runs. Strata then removes the read of the pods and the news `image`. |
| `newer` | Palette | Palette adds a component for a newer version of a pack. A newer version is a choice, so the rule `newer` sends a digest only. |
| `lost` | The observer | Nothing removes it. Only the observer knows that its checks fail to reach Palette, and that state is no health of a cluster. |

## What the delete of a version checks

Palette refuses the delete of a profile version while one of these uses it, in
any project, also a project that the key cannot read:

- a cluster that runs the version
- a cluster template that links the version and is not deleted
- an edge host that the version is bound to

The refusal has the code `DeletionResourceInUseError`, and names the kind of the
first consumer that it finds, in the order of the list above. A template blocks
the delete also when no cluster runs the version. The refusal is HTTP `500`, and
its message names the consumer, for example `Unable to delete the resource as
strata-live-template clustertemplate(s) in-use`.

`GET /v1/clusterprofiles/<uid>` names the clusters in `status.inUseClusters`
and `status.inUseClusterUids`, and the templates in
`status.inUseClusterTemplates`, each with `uid`, `name`, `projectUid`, and
`kind: clustertemplate`. Palette computes the three lists when it is asked, with
the query of the delete check. When one query fails, all three lists are empty.
The profile document names no edge host.

So [`strata consumers`](../../commands/consumers.md) counts the clusters and the
templates of the profile document, and searches the edge hosts.
[`strata list --detail`](../../reference/cases/list.md#the-consumers-of-a-version)
counts the same clusters and templates. A live run shows it: a version that a
template links, and that no cluster runs, counts one template and no cluster.
See [template.sh](../../development/live-runs.md#templatesh).

## The variables route

`GET /v1/clusterprofiles/<uid>/variables` gives `{"variables":[]}` for a version
that declares no variables. When Palette does not have the version, the route
answers HTTP `404` with the code `ResourceNotFound`, as the profile document
does.

An older Palette with no variables route also answers 404. So after a 404 of
the variables route, strata reads the profile document again. When that read
answers HTTP 404, the version is gone: the record fails, and `verify` reports
the version as gone. Another error of that read stops the record. When strata
can read the profile, it records no variables and sets `variablesUnavailable`.
[`verify.sh`](../../development/live-example.md#the-checks-of-verifysh) checks
these answers on the live tenant.

The route gives `********` in place of a secret of a sensitive variable:

| Variable | `defaultValue` | `options[].value` |
| --- | --- | --- |
| Sensitive, not a dropdown, with a default value | `********` | as it is |
| Sensitive, not a dropdown, with no default value | `""` | as it is |
| Sensitive dropdown | as it is | `********` |

The label and the description of each option stay. A live run shows the first
row: see the check `masked-route-mask` of
[masked-default.sh](../../development/live-runs.md#masked-defaultsh). The code
of Palette shows the other rows; no live run shows them yet. The variables
route of a cluster gives one more mask: see
[Cluster copies](./clusters.md#cluster-copies).

## The body of a swap

`tenant.sh repave` asks `POST /v1/spectroclusters/<uid>/validate/repave` if a
move of a cluster to another profile version repaves it. The route answers for
a cluster with only the profiles that the body names. It gives the same answer
with and without `replaceWithProfile` in the body: see
[the repave route](./validate-routes.md#post-v1spectroclustersuidvalidaterepave).
So the script sends the body of a swap. The body names each profile of the
cluster by its uid, with the new version and its `packValues` in place of the
old version.

An earlier script sent another body: the old version alone, with
`replaceWithProfile` and the `packValues` of the new version. The route answers
for that body as for the old version with the values of the new version. The
tags of the old version stay: see
[The sent tag](./validate-routes.md#the-sent-tag). Stage 2 and stage 4 of
[tag-only.sh](../../development/live-runs.md#tag-onlysh) ask about a change of
the tag of the OS pack with each body:

| The move of cluster A | The body of a swap | The earlier body |
| --- | --- | --- |
| 1.0.0 to 1.0.2: the tag `24.04` to `LTS__24.04` | No repave. | No repave. |
| 1.0.0 to 1.0.3: the tag `24.04` to `LTS__24.x` | No repave. | No repave. |
| 1.0.2 back to 1.0.0 | No repave. | No repave. |

The three versions hold one pack version of the OS pack, with one pack uid and
the same values. The route gives a reason for a pack of the OS or Kubernetes
layer with another version or other values. It also gives one for a pack that
one side does not hold: see [the codes](./validate-routes.md#the-codes-of-a-reason). So
the code of Palette shows no repave for the body of a swap too, and a live run
shows it.

`compare --repave` sends the earlier body when the move keeps the name and the
version of each OS and Kubernetes pack. Its body also names each other profile
of the cluster by its uid. That body gives the values of the cluster to the
variables of the two sides: see
[The variables of the two sides](./validate-routes.md#the-variables-of-the-two-sides).

## A variable in a field that repaves

A profile version can read a profile variable in a field that repaves a
cluster. When the cluster does not run that version, it holds no value for the
variable. A live run asks `POST /v1/spectroclusters/<uid>/validate/repave`
about such a move:

- Cluster A runs the release version 1.0.0. Its Kubernetes pack has the kubeadm
  command `chmod 600 /var/lib/kubelet/config.yaml`.
- Version 1.0.1 declares the variable `strata_mode`, with the default `600`.
  Its command is
  `chmod {{.spectro.var.strata_mode}} /var/lib/kubelet/config.yaml`. Its CSI
  pack also has another `reclaimPolicy`, which does not repave.

| The body of the request | The answer of Palette |
| --- | --- |
| The uid of 1.0.1 in place of 1.0.0, and the uid of the add-on profile of the cluster, with no `packValues` and no `variables[]`. `compare --repave` of strata 0.40.0 and before sent this body. | No repave. |
| The body of a swap: the uid of 1.0.1 and its `packValues` in place of 1.0.0, and the uid of the add-on profile. It has no `variables[]`. `tenant.sh repave` sends this body. | No repave. |
| The earlier body of `tenant.sh repave`: one profile, the uid of 1.0.0, `replaceWithProfile` 1.0.1, and the `packValues` of 1.0.1, with no `variables[]`. `compare --repave` now sends this body, with the uid of the add-on profile too. | Repave: `PackValuesUpdated`, `kubernetes`, `kubeadmconfig.postKubeadmCommands`. |
| The same, with `strata_mode` `600`, the default | The same repave. |
| The same, with `strata_mode` `644` | The same repave. |

So the value that the body gives a variable does not change the answer. The
code of Palette shows the same: the route gives the same answer with and
without `variables[]` in the body. So `compare --repave` sends no
`variables[]`.

The earlier body gives the variables of 1.0.1 the values of the cluster. Cluster
A gives no value to `strata_mode`, because 1.0.0 does not declare it. So
Palette compares the command of 1.0.1 with no value for the variable, and says
repave. The body of a swap gives the variable its default, `600`, so Palette
says no repave. See
[The variables of the two sides](./validate-routes.md#the-variables-of-the-two-sides).

No run applies such a version to a cluster, so no run shows which answer the
nodes follow. `compare --repave` marks the key of such an answer
`from a variable`: see
[A key from a variable](../../reference/cases/compare.md#a-key-from-a-variable).
Stage 8 of [repave.sh](../../development/live-runs.md#repavesh)
asks with each body: `examples/live/repave.sh 8`.

## A variable that the profile does not declare

A manifest can name a profile variable, `{{.spectro.var.NAME}}`, that its
profile does not declare. A live run asks Palette to create two add-on profiles
of this kind. Each profile has a manifest layer of two ConfigMaps, and one
ConfigMap names the variable `strata_undeclared`:

| The document that names the variable | The create | Cluster A |
| --- | --- | --- |
| The first document | HTTP `404` with the code `PackManifestVariablesUndefined`. Palette makes no profile. | It gets nothing, because no profile is there. |
| The second document alone | Palette makes the profile. | The layer is ready, with `PackServicesReady`. The ConfigMap of the second document holds the text `{{.spectro.var.strata_undeclared}}` as it is. The ConfigMap of the first document holds its plain value. |

So the create can take a manifest that names a variable that the profile does
not declare. Then a cluster that runs the profile gets the text of the
variable, and not a value. The checks are in
[undeclared-variable.sh](../../development/live-runs.md#undeclared-variablesh).

## Macros

A macro is a name and a value, with no version, no history, and no digest
([Macros](https://docs.spectrocloud.com/clusters/cluster-management/macros/)).
`GET /v1/projects/<uid>/macros` lists the macros of a project; `POST` adds one,
`PATCH` changes one, `PUT` replaces the whole set, and `DELETE` removes one.

A profile whose manifest reads a user macro, `{{.spectro.macro.<name>}}`, has
`status.hasUserMacros: true`. A profile that reads none has `false`.

`GET /v1/spectroclusters/<uid>/packs/resolvedValues` gives, for each profile a
cluster runs, a map from each placeholder to the value Palette gives it now.
The map holds every macro that Palette can resolve for the profile, and not only
the macros that the profile reads. The system macros are in it too, such as the
cluster name and the region. It gives a new macro value at once.

`GET /v1/clusterprofiles/<uid>/packs/resolvedValues` resolves the macros of a
profile version with no cluster. It gives one `resolved` map, and not one map
for each profile. The map holds the user macros of the scope of the version
and the system macros. A system macro of a cluster, such as
`{{.spectro.system.cluster.name}}`, has an empty value there.
`GET /v1/clustergroups/<uid>/packs/resolvedValues` answers HTTP 404
`ResourceNotFound` for a group that Palette does not have. The message starts
with `Cluster Group '<uid>' is not found`.

When a macro gets another value:

- The profile and its record do not change: `verify` of the record reports `OK`.
- The copy that a cluster holds does not change: `verify` of a cluster record
  without the digests of its macro values reports `OK`.
- No notification opens for the cluster, and the audit log of the cluster
  holds no entry for it.

The cluster still gets the new value. Palette writes it into the running
cluster on its own, with no update to accept. A live run read it inside the
cluster 11 minutes after the change, and a run before it 13 minutes after. So a
cluster runs the new value, and its record, its copy, its notifications, and
its audit log stay as they were. The digests of `snapshot --macros` show it:
see [Macros](../../commands/snapshot/cluster.md#macros).

A create, a change, or a delete of a project macro writes no audit entry, at
project or tenant scope. No audit entry names a macro.

The two paths of a new macro value, from the change to what it holds:

```mermaid
flowchart TD
  change["a new macro value<br/>no audit entry, no notification"]
  poll["the next read of the agent"]
  quiet["the cluster runs the new value<br/>record, copy, and audit log: no change"]
  pending["a repave waits for approval<br/>source hubble, no macro named"]
  updates["an update of the cluster profiles:<br/>refused"]
  delete["a delete of the cluster:<br/>waits in Deleting"]
  approve["an approval: no audit entry<br/>the nodes are replaced"]
  change --> poll
  poll -- "the macro is in a field that does not repave" --> quiet
  poll -- "the macro is in a field that repaves" --> pending
  pending --> updates
  pending --> delete
  pending --> approve
```

When a macro is in a field that repaves a cluster, a change of its value does
not replace the nodes. An example of such a field is
`kubeadmconfig.postKubeadmCommands` in the Kubernetes pack. At the next read of
the agent, Palette puts the cluster in a repave that waits for approval
(`status.repave.state: Pending`). This is one agent poll after the change. It
opens no notification for it.

`GET /v1/spectroclusters/<uid>/repave/status` gives the record. The source is
`hubble`, and not a person. The one reason is `PackValuesUpdated`,
`Pack 'kubernetes' values are updated`, with the key that differs and the
resolved values on each side. It names no macro, so nothing in the record says
that a macro caused it.

A cluster that had no repave has no record. For that cluster the route gives
HTTP 404 with the code `ResourceNotFound`. It is the answer of Palette for a
tenant with no such object, as an empty listing is.

While the repave waits, Palette refuses an update of the cluster profiles:
`Cluster update failure as cluster repave is pending for approval`. Palette also
refuses to delete a macro that a cluster reads.

A repave that waits for approval also holds a delete of the cluster. The delete
puts the cluster in `Deleting`, and the agent removes nothing while the repave
waits. In a live run, the cluster stayed in `Deleting` for 37 minutes. Its EC2
instances kept running, and `tofu destroy` failed with
`context deadline exceeded`. After an approval of the repave, the instances were
gone in four minutes. The approval writes no audit entry.

A cluster record holds the repave that waits, with the reasons of Palette, and
`compare` and `verify` name it.
[macro-repave.sh](../../development/live-runs.md#macro-repavesh) shows it on
cluster A. See
[Whether a repave waits](../../commands/snapshot/cluster.md#whether-a-repave-waits).
