# Questions for a record

A record is a JSON document, so `jq` can ask it a question. `compare` shows what
differs between two records. It does not show what a third record holds. Each
question on this page has one `jq` line, its output, and a link to the field
that it reads. [JSON documents](documents.md#strata-snapshot1) names each field,
and `strata schema snapshot` prints the schema of a record. A `jq` line reads
the file, and sends no request to Palette.

<div class="playground-demo">

`just playground record-questions` serves this tenant on this machine, with no key and no cost.

</div>

The questions read the records of the project `dev`. The clusters `payments` and
`search` run `aws-stack@1.1.21`, and `ledger` runs `aws-stack@1.1.0`. The saved
tag filter `production` selects the three clusters by their label `env=prod`:

```text
{{#include ../output/questions-records.txt}}
```

## Which packs does this version pin, and at which versions?

```text
{{#include ../output/questions-packs.txt}}
```

Each line is the `key` of a pack and its `version`, from
[`packs[]`](documents.md#strata-snapshot1).

## Which registry does each pack come from?

```text
{{#include ../output/questions-registries.txt}}
```

The CSI pack comes from the OCI registry `Palette Registry`, as
[`packs[].registryName`](documents.md#strata-snapshot1) shows.

## Which values set a key, such as `replicaCount`?

```text
{{#include ../output/questions-values.txt}}
```

Each line gives the pack, the path of the key in
[`packs[].valuesCanon`](documents.md#strata-snapshot1), and the value.

## Which images does the version name?

```text
{{#include ../output/questions-images.txt}}
```

Each line is a pack and one image that its values declare, from
[`packs[].images`](documents.md#strata-snapshot1).

## Who is bound on this cluster?

```text
{{#include ../output/questions-bindings.txt}}
```

Each line is a role binding of
[`rbacs`](../commands/snapshot/cluster.md#the-policy-tier) in the policy tier:
its namespace, empty when it has none, its role, and its subjects.

## Which variables does the version declare, and which ones are sensitive?

```text
{{#include ../output/questions-variables.txt}}
```

The line gives the `name` and the mark `isSensitive` of each entry of
[`variables[]`](documents.md#strata-snapshot1), and no value.

## Which records of a fleet folder hold this version?

```text
{{#include ../output/questions-fleet.txt}}
```

The records of `payments` and `search` name `aws-stack@1.1.21` in
[`source.cluster.profiles[]`](documents.md#strata-snapshot1), and the record of
`ledger` does not.
