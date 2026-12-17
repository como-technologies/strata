# A record with no network

A record can come from the saved answers of Palette, or from a candidate file
of a version that is not in Palette yet. Neither needs a key.

## The saved answers of Palette

`--raw-dir` saves the API responses and the time of the read. `--from-raw`
builds the same snapshot from them later, with no network and no key. The two
options exclude each other. An optional ref after `--from-raw` fills
`source.ref`. For a directory of a cluster, a ref of the form
`cluster:<uid>/<profile>` also selects that one profile. Strata checks the ref
against nothing else in the directory. The record keeps the time of the read,
not the time of the rebuild, so `verify` reports the version as unchanged since
Palette answered:

```text
{{#include ../../output/snapshot-raw.txt}}
```

`scope.json` keeps the project. A directory with no `scope.json` builds a
snapshot at tenant scope.

Strata reads a saved file with the rule of
[Numbers](../../internals/hashes.md#numbers), as it reads an answer of Palette.
A number that its float does not hold is its text, and the saved file holds that
text in quotes. So `--from-raw` builds the record of the fetch.

`registries.json` keeps the registry listing of Palette, when the record read
it for the name of the registry of each pack. So `--from-raw` gives each pack
the same `registryName`. A directory with no `registries.json` builds a record
with no `registryName`, and the same root. See
[The registry of each pack](profile-version.md#the-registry-of-each-pack).

`profile.json`, `cluster.json`, and `manifests.json` keep the values of each
pack. The read already wrote `********` over each value whose schema format is
`password`: see
[Secrets in the values](../../internals/palette/profiles.md#secrets-in-the-values).
Before the save, strata writes `********` over each value whose key names
a password, and over the console address of a pack of virtual machines. The
record of the directory is the record of the fetch. When the parser cannot read
the values of a pack, and they can hold a password, the save gives `serialize`.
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
[record](other-objects.md#the-config-that-a-cluster-group-gives). When strata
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

## A version before you publish it

`--from-candidate` builds a snapshot from a candidate file, or from a profile
export of Palette. See [strata candidate](../candidate.md),
[A profile export of Palette](../../reference/candidate-file.md#a-profile-export-of-palette), and
[Review a change before you publish it](../../use-cases/review.md).
