# The hashes and the root

This page tells how strata calculates the root. You do not need it to use
strata.

## Three hashes for each pack

A profile is a list of packs, in the order the profile stores them. Strata calculates three hashes for
each pack, so a report can say which part of a pack changed:

| Hash | Calculated from | Palette concept |
| --- | --- | --- |
| `identity` | the pack name, layer, type, tag, version, `packUid`, and `registryUid` | which pack build the layer references |
| `upstream` | the `digest` on the pack reference of the profile | the digest that Palette lists for the pack version: see [The pack-ref digest](./palette/packs.md#the-pack-ref-digest) |
| `authored` | the canonical values, the content of each attached manifest, and the params | the configuration of the pack on the profile |

The [change flags](../reference/impact.md) `IDENTITY`, `UPSTREAM`, and
`AUTHORED` show which of the three hashes differ. `UPSTREAM` shows a move of
the upstream hash only when the version is the same: a new version always has
a new digest.

## The node hash and the root

```text
node = sha256(identity + upstream + authored)
root = sha256(variablesHash, [key, node] for each pack, in profile order)
```

`key` is `<layer>/<name>`. `variablesHash` covers the profile variables: the
configuration interface of each deployment. The variables are not part of a
pack, so they have their own hash.

The hash keeps a fixed set of fields of each variable, and drops the rest:

- the name, the display name, and the description
- the format, the default value, and the regex
- the flags `required`, `immutable`, `hidden`, and `isSensitive`
- the input type
- the label, the value, and the description of each option

It keeps no id, and no `default` mark of an option. Strata sorts the variables by name before it hashes them, so the
order in which Palette lists them does not reach the hash either.

A sensitive variable arrives masked. Palette serves `********` in place of the
secret, in the default value or in the option values: see
[The variables route](./palette/profiles.md#the-variables-route). So the hash
reads the mask, and a change to the secret does not move the root. A pack value
whose schema format is `password` arrives masked too: see
[What the root does not cover](#what-the-root-does-not-cover).

The hash reads `********` as an empty default value for a sensitive variable
that is not a dropdown. The variables route of a cluster gives the mask also for
an empty default value, and the route of a profile does not. So the hash cannot
tell an empty default value from a secret one. A record holds the default value
as Palette gives it.

```mermaid
flowchart TD
  root["root"]
  vars["variablesHash"]
  root --> vars
  root --> n1["node: os/ubuntu-aws"]
  root --> n2["node: k8s/kubernetes"]
  root --> n3["node: addon/cert-manager"]
  n2 --> i["identity"]
  n2 --> u["upstream"]
  n2 --> a["authored"]
```

The root and the node hashes form a Merkle tree. A change in any pack changes
its node hash, and so the root. Two profile versions with the same root are the
same release.

The root does not cover the uid, the name, the version, the project, the labels,
the cloud type, or the type of the profile. So the dev and prod copies of a
version, and a candidate and its published version, can have one root.

## When Palette does not serve the variables

A Palette that does not serve the variables endpoint answers `404` or `405`: see
[The Palette API](../reference/palette-api.md). Strata then reads the version as
one with no variables, and the root is the root of a version with no variables.
That root is correct for what strata read. It is not the root that the same
version gets from a Palette that serves the endpoint. So a record of a version
that has variables, written before such an upgrade, does not verify after it:
`verify` reports drift. A record of a version with no variables keeps its root.

The record holds `source.variablesUnavailable`, which is `true`, and `compare`
prints a note that names the side. Record the version again after the upgrade.

## The canonical form

The text of a value can change between two reads, in whitespace or in key order,
while its meaning does not. A text diff changes with each such rewrite. The
hashes do not. Strata reads the values and the manifests as YAML, and writes them as JSON
with sorted keys, before it calculates a hash.

The JSON is also YAML that means the same value. Strata writes each string as
JSON does. It also writes `\uXXXX` for each character that a YAML parser does
not read again as itself.

These are DEL, U+0080 to U+009F, U+2028, U+2029, U+FFFE, and U+FFFF. A parser
reads U+0085, U+2028, and U+2029 as a line break, and refuses the other
characters. One case stays: a key of more than 1024 characters. YAML limits a
key of one line to that length.

A value that is not valid YAML, such as an unquoted Go template, gets another
treatment. Strata hashes the trimmed text, and the report says so. `--full`
prints a unified diff of the raw text for each changed value and for each changed
manifest, so such a value shows its change too.

### Numbers

Strata reads a number that no 64-bit integer holds as a float of 64 bits. Such
a float keeps about 17 significant digits. JSON writes the float with the
shortest text that gives the same float, such as `0.1` or `1e+41`.

When that text has the value of the number in the YAML, the canonical form keeps
the text of JSON. So `1.50`, `15e-1`, and `+1.5` each give `1.5`, and no hash
changes. When the text has another value, the canonical form keeps the text of
the YAML, as a string. So two numbers that differ after the 17th significant
digit give two hashes.

For example, the 42 digits `333…334` give the float `3.3333333333333332e+41`, and
so do the 42 digits `333…333`. The canonical form holds each one as its 42 digits
in quotes. A string with the same digits has the same hash. The same rule holds
for an integer that 128 bits hold, such as the 27 digits
`123456789012345678901234567`.

Three floats have no JSON number: `.inf`, `-.inf`, and `.nan`. The canonical form
holds each one as that text, as a string.

Strata compares the values of the two texts only for a decimal number. So an
integer in base 16, 8, or 2 that 64 bits do not hold keeps its text, as a
string. An example is `0x10000000000000000`. An integer in such a base that 64
bits hold is a number, such as `16` for `0x10`.

### Two keys with the same text

Each key of a map in the canonical form is text. The parser reads a key such as
`1.5`, `true`, or `null` as a number, a boolean, or null. The canonical form
writes such a key as its text. So two keys of one map can have the same text:
`1.5` and `"1.5"`, `true` and `"true"`, or `null` and `"null"`. A number that
its float does not hold is its text too: see [Numbers](#numbers). Two keys that
differ only in a tag, such as `!custom x` and `x`, also have one text.

The canonical form refuses such a map, as it refuses a key that is a map. The
values do not parse, so strata hashes their trimmed text. A change of the value
of either key changes the hash, and so the root. `valuesParseError` or
`contentParseError` names the text of the two keys. The reader of strata,
`FirstRead`, refuses two keys that are one value, such as `x` and `x`, or `1.5`
and `1.50`. It also refuses two number keys that give one float, such as two
integers of 27 digits that differ only in the last digit. Its error has the
words of the parser.

Helm reads the values of a chart into a map whose keys are text. It keeps one of
the two values, and the value that it keeps can change from one read to the
next. So the values have no one meaning, and the canonical form does not choose
a value.

### Values that the parser cannot read

The parser cannot read some values, for example values with two equal keys, or
with a line that does not parse. Strata finds a password only in values that it
reads. So it cannot mask such values, and it keeps no copy of them where a mask
needs them:

- The record of a cluster group holds no values. Its `valuesHash` covers the
  text as Palette gives it, so a new password changes the hash.
- A saved directory of a cluster group holds no such values. `save_dir` gives
  `serialize`, which names `cluster.json`, and writes no file. See
  [The saved answers of Palette](../commands/snapshot/no-network.md#the-saved-answers-of-palette).
- A pack of a draft with a password field and such values stops the record and
  the save with `serialize`, which names the pack. See
  [Secrets in the values](palette/profiles.md#secrets-in-the-values).
- A pack whose values can hold a password stops the record and the save in the
  same way. Their text holds `password`, in capitals or not, or a backslash. A
  pack of virtual machines can hold its console address, so its values stop
  them too. See
  [A key that names a password](palette/profiles.md#a-key-that-names-a-password).
- A manifest whose content can hold a Secret stops the record and the save in
  the same way. The message names the manifest. Such content holds `Secret`
  or a backslash. See
  [A Secret in the content of a manifest](palette/profiles.md#a-secret-in-the-content-of-a-manifest).

The masks read each other value as the canonical form reads it. So the mask
covers a value with a tag, a value beside an integer of 65 to 128 bits, and
each document of the values. When two keys differ only in a tag, it covers the
value of each key. In a document that can hold an alias, the mask also covers
each scalar that is the same as a masked value: see
[An alias of a masked value](palette/profiles.md#an-alias-of-a-masked-value).
The masks refuse a text that can hold the tag of binary data, also when the
parser reads it: see
[The tag of binary data](palette/profiles.md#the-tag-of-binary-data).

## What the root does not cover

| Not hashed | Why |
| --- | --- |
| The pack schema and the presets | Palette does not store them on a profile. They belong to the pack version in the registry. A preset that a profile applies goes into the values, which `authored` covers. See [What Palette does](./palette/packs.md#pack-schema-and-presets). |
| The values that a cluster gives its variables | They are the input of a run, not the release. Some are secrets. |
| The `default` mark of an option of a variable | A record of strata 0.33 and before does not hold it. If the hash covers it, the root of such a record moves. A record keeps the mark as `options[].default`, and `behind` and `compare --validate` read it: see [What the route does not check](../commands/compare/validate.md#what-the-route-does-not-check). |
| The consumers, the fetch time, and the project | They describe a moment, not the release. |
| The uid of a manifest, and the digest Palette reports for it | Palette mints the uid for each copy. `authored` covers the name and the content hash of each manifest, sorted by name. |
| The annotations of a pack reference | A record keeps `imageId` alone outside the root, in `annotations`, and names the provider type of an OCI registry as `registryProviderType`. `compare`, `verify`, and `same-release` name a new `imageId`: see [A new machine image](../reference/impact.md#a-new-machine-image). |
| Whether Palette marks a pack reference invalid | It is what Palette says about the registry: the registry deleted the tag, and the content stays. A record keeps it as `invalid` and `invalidReason`. See [A registry deletes the tag of a pack](../use-cases/invalid-pack.md). |
| The bytes of each image and chart that a pack pulls | The values name each image by a tag or a digest, and each chart by a version. `authored` covers that text. An image pushed again under the same tag keeps the text, so the root does not move. A digest in the text moves the root. See [A vendor rebuilds an image under one tag](../use-cases/image-tag.md). A chart pushed again under one version keeps its first digest in Palette, so the root does not move: see [What OK means for a Helm pack](../reference/cases/verify.md#what-ok-means-for-a-helm-pack). |
| The secret behind a masked value | Palette serves `********` in place of a pack value whose schema format is `password`. Strata writes the same mask over each pack value whose key names a password, and over the console address of a pack of virtual machines. `authored` covers the mask, so a change of the secret does not move the root. `same-release`, `compare`, and `verify` name the pack and the path of each masked value. A record holds no list of the paths: the values give them. See [Secrets in the values](palette/profiles.md#secrets-in-the-values) and [A secret changes in a pack value](../use-cases/masked-value.md). |
| The values of a Secret in a manifest | Strata writes `********` over each value of `data` and `stringData` of each Secret in the content of a manifest. `contentHash` covers the masked content, so a new value of a Secret is no change of its manifest, and the root does not move. Strata writes the mask over each field that holds the digest of the content of such a manifest too, and the root covers no digest of a manifest. `same-release`, `compare`, and `verify` do not name such a value. See [A Secret in the content of a manifest](palette/profiles.md#a-secret-in-the-content-of-a-manifest). |
| The value of a macro | The content holds the macro name, `{{.spectro.macro.<name>}}`, and the root covers that text. Palette gives the value when it applies the profile, and a value can be a secret. `snapshot --macros` keeps the digest of each value on a record of a version, a cluster, or a cluster group, outside the root, and `verify` checks it. See [A macro value changes](../use-cases/macros.md). |
| Whether an update waits for a cluster | It is what Palette says about the copy, not the copy. A cluster record keeps it as `updatesPending`. See [Whether an update waits](../commands/snapshot/cluster.md#whether-an-update-waits). |
| The cluster templates that link a version | A template links the version, and the content stays the same. Palette shows the templates, and `strata consumers` counts them. See [The cluster templates of a version](../commands/snapshot/profile-version.md#the-cluster-templates-of-a-version). |
| Whether a repave waits for a cluster | It is what Palette says about the cluster, not the copy. A cluster record keeps it as `repavePending`. See [Whether a repave waits](../commands/snapshot/cluster.md#whether-a-repave-waits). |
| Who changed a version, and when | The audit log of Palette holds that. `verify --who` reads it. See [Who changed it](../commands/verify.md#who-changed-it). |
| The kind of a record, and the members of a cluster group | They say where the profiles are, and not what they are. See [Other objects that hold profiles](#other-objects-that-hold-profiles). |

## The content digest

The root answers "did this object change". A second question is "is this the
same version", and the root cannot always answer it: see
[Manifest pack uids](./palette/packs.md#manifest-pack-uids). So two publishes of one definition can have two roots: when the definition holds
a manifest pack, or when the second publish takes a pack from another registry.

The content digest answers the second question:

```text
content = sha256("content/1", variablesHash,
                 [key, version, upstream, authored] for each pack, in profile order)
```

The input is a JSON object with sorted keys and no whitespace: `digest`,
`packs`, and `variables`. A change to what the digest covers is a new tag,
`content/2`. A test holds the digest of one fixture, so such a change is a
decision and not an accident.

It omits the tag, the pack uid, the registry uid, and the pack type. It
keeps `upstream`. So a pack that a team copies to another registry by digest
keeps its content digest. A pack with other bytes under the same version does
not.

| Case | The root | The content digest |
| --- | --- | --- |
| Two publishes of one definition, with a manifest pack or from another registry | different | equal |
| The same build under another tag name | different | equal |
| A pack copied to another registry by digest | different | equal |
| A pack from another kind of registry, with another archive | different | different |
| An edit of a value, a manifest, or a variable | different | different |
| Palette returns the values in another key order | equal | equal |
| The same packs in another order | different | different |
| A pack whose registry lists no digest, as two archives | equal | equal |

The last row is a limit of the registry, not a rule: some registry kinds give
no digest for a pack. See
[What no run covers](./palette/limits.md#what-no-run-covers). Then `upstreamSource` is
`none`, and neither digest covers the archive: two archives under that version
have one root. The knurl adapter refuses such a leaf, because nothing pins it by
content.

Strata names such a pack in each report, because an equal root does not show an
equal archive for it:

- `compare` prints a `note` that names it, and a line under the pack.
- `verify` reports a record that holds one as `UNVERIFIED` and exits `1`, when
  the content is the same. `--allow-no-digest` accepts it: see
  [verify](../commands/verify.md#the-verdicts).
- `same-release` refuses a pair that holds one, unless `--allow no-digest`
  accepts it.

A manifest pack also has `upstreamSource: none`, and it is not such a pack. It
comes from no registry and has no archive: its content is the manifests of the
profile, which `authored` covers.

A tool that pins a profile version by digest pins the content digest. `verify`
keeps the root, because an edit in place is a change to one object.

## Two differences that are not content

The hash keeps two fields that can differ for the same content. Strata does not
drop them from the hash: then each root that exists changes, and the snapshot
needs a new schema id, `strata-snapshot/2`. `compare` and `same-release` recognize the
two cases instead.

| Case | Hash field | What strata does |
| --- | --- | --- |
| The same build under another tag name | `tag` in `identity` | `compare` marks the pack `tagRenamed` and says `SAME CONTENT`. `same-release` passes the pair. `verify` reports a rename in place as `DRIFT`. A hash without the tag misses that edit. |
| A manifest pack in two profiles | `packUid` in `identity`, which Palette gives each profile | `compare` marks the pack `mintedUidOnly` and says `SAME CONTENT`. `same-release` passes the pair. A pack from a registry keeps its `packUid`, which names the build of the registry. |
| A candidate with a pack from a registry that Palette does not sync, and the published version | `packUid` in `identity`, which Palette gives at the create | The pack of the candidate has no `packUid`, and neither side has a digest. `compare` marks the pack `mintedUidOnly` and says `SAME CONTENT`. `same-release` passes the pair with `--allow no-digest`. |

## Clusters

A cluster holds a copy of each profile version that it runs. Strata hashes each
copy exactly as it hashes the profile:

- The applied packs of the cluster replace the published packs.
- The manifests entry of the cluster for that profile replaces the manifests of
  the profile.
- The variable definitions come from the cluster.

So a cluster that runs a recorded version has the root of that record. The
cluster variables endpoint repeats the definition fields of the profile
endpoint, with one more mask over a default value. The hash reads no mask of a
default value. So the copy of a profile with a variable has the variables hash
of the profile: see [Cluster copies](./palette/clusters.md#cluster-copies). A cluster on a
version that pins other pack builds shows `IDENTITY`. An edit of the pack values
on the cluster, and a version that differs in values alone, each show
`AUTHORED`.

Without a profile selection, a cluster snapshot covers each applied profile in
canonical order. The cluster or infra profile comes first, then the others by
name. The packs of each profile keep their order. The variables are merged and
sorted by name. Palette lists the profiles of a cluster in an order that carries
no meaning: see
[The order of the profiles of a cluster](./palette/clusters.md#the-order-of-the-profiles-of-a-cluster).
So two clusters built from one definition have one merged root.

The tiers of a cluster record are outside the root. Each tier has its own hash:
the sha256 of the canonical JSON of its fields, in [The canonical form](#the-canonical-form).
Strata reads each JSON answer of Palette with the rule of [Numbers](#numbers).
So a field of a tier holds a number that its float does not hold as its text,
and the hash covers each digit.
The `running` tier is in the order of profile uid and then pack name, and the
`shape` tier holds its machine pools in the order of their names, so the order
that Palette lists them in does not change a hash. The hash of `policy` does not
cover a role binding of the system: see
[A role binding of the system](../commands/snapshot/cluster.md#a-role-binding-of-the-system). See
[More of the cluster than its release](../commands/snapshot/cluster.md#more-of-the-cluster-than-its-release).

## Other objects that hold profiles

An edge host, a cluster group, and the update that waits for a cluster hold
profiles in the shape of a cluster, and strata hashes them as it hashes a
cluster, with two differences:

- The manifests of each profile come from the profile, and not from a copy: an
  edge host and a cluster group hold none, and the update that waits has none
  yet.
- An edge host and a cluster group give no variable values, so the variable
  definitions come from the profile. So a record of an edge host has the root of
  the profile bound to it. A profile of `@pending` that the cluster does not run
  yet has no definitions on the cluster, so the record holds none for it.

`kind`, `members[]`, and `pending` are outside the root.

An app profile holds tiers. Strata hashes each tier as a pack in the layer
`app`:

| Pack field | From the tier |
| --- | --- |
| `name` | its name |
| `type` | its type, such as `helm`, `manifest`, or `operator-instance` |
| `tag` and `version` | its version |
| `packUid` | its source tier, `sourceAppTierUid` |
| `registryUid` | its registry |
| `values` | its values |
| `params` | its properties, each name and its value |
| `manifests` | the content of each manifest of the tier |

A tier has no digest, so `upstream` is the hash of nothing, and
`upstreamSource` is `none`. An app profile has no variables.

## The digest of each registry kind

`upstream` comes from the pack reference digest, or from the pack summary
digest when the reference has none. `hash.upstreamSource` in the snapshot says
which: `packRef.digest`, `packSummary.digest`, or `none` when Palette gives
neither. A pack from a registry with `none` has an unknown upstream: see
[The content digest](#the-content-digest). Strata hashes the digest as Palette stores it, a Helm digest in bare hex
included. See
[What Palette does: the pack-ref digest](./palette/packs.md#the-pack-ref-digest).
