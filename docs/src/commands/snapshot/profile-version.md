# A profile version or a pack version

`<name>@<version>` records one profile version, and `pack:<name>@<version>`
one pack version from a registry. [strata snapshot](../snapshot.md) gives the
options, and [More cases](../../reference/cases/snapshot.md#a-profile-version-or-a-pack-version)
gives the edge cases.

## Record a profile version

The last line names the file and the root:

```text
{{#include ../../output/snapshot-profile.txt}}
```

The record holds the root, its source, and a hash for each pack:

```text
{{#include ../../output/snapshot-record.txt}}
```

| Field | What it holds |
| --- | --- |
| `packs[]` | One hash for each pack, the values in their canonical form and as Palette gave them, and the manifests. [The hashes and the root](../../internals/hashes.md) explains the hashes. |
| `variables` and `source.consumers` | The variables, and the clusters that used the version. |
| `source.projectUid` | The project. `verify` checks the record there, also after a rename of the project. |
| Each other field | See [JSON documents](../../reference/documents.md#strata-snapshot1). |

## Record the newest version

`<name>@latest` takes the highest version that is not a pre-release, by [the rule of `@latest`](../../reference/refs.md#rules), and the note `@latest is` names it:

```text
{{#include ../../output/snapshot-latest.txt}}
{{#include ../../output/snapshot-latest-version.txt}}
```

## The draft of a version

| Case | What strata records |
| --- | --- |
| `<name>@<version>@draft` or `<uid>@draft` | The draft that a person makes with an edit of a published version and no publish. `source.template` is `draft`, and `source.ref` keeps `@draft`. The record holds the values of the draft, and the draft content of each manifest that the draft changed. |
| A version with no draft | Exit `2` with `no-draft`. |
| A version that nobody published | Its draft. `<name>@<version>` and `<uid>` record that draft with no `@draft`, and the record says `source.template` `draft` too. `list --detail` marks the version `draft`: see [strata list](../list.md). |
| `compare <ref> <ref>@draft` | It shows what the publish changes. See [Review a draft before its publish](../../use-cases/draft.md). |

`<name>@<version>@draft` records the draft, and not the published template:

```text
{{#include ../../output/draft-record.txt}}
```

## The registry of each pack

A record names the registry of each pack in `registryName`, beside `registryUid`, because two registries can have the same pack version:

```text
{{#include ../../output/pack-record-registry.txt}}
```

## Record a pack version

`pack:<name>@<version>` records one pack version from a registry, with the
values that the registry ships. `verify` on that record reads the registry
again, so it says whether a published pack version still serves the content it
served. See [What changed between two pack versions](../../use-cases/pack-versions.md).

## Where to keep a record

Strata does not decide where you keep a record. Two places are usual, and each
one answers a different question:

| Where | What it gives | What it costs |
| --- | --- | --- |
| The repository, beside the code that publishes | A review, an author, and a date for each release. `git log` on the file says which commit pinned a release. | The job that publishes must push. |
| An object store, beside the state of the pipeline | Every job that publishes already writes there, and nothing new needs a token that pushes. | The history is the store's, not the repository's. |

A record holds each pack's values, params, and manifests in full, with the
masks of [Secrets in the values](../../internals/palette/profiles.md#secrets-in-the-values).
A record does not hold the value of a sensitive profile variable. Each other
secret stays: a secret in a value that the schema does not mark and whose key
names no password. A secret in a manifest outside a Secret stays too. Keep a
record that carries such a secret in the object store, and not in the
repository. A cluster record also holds the value of each variable that nobody
marked sensitive: see [What a cluster record holds](cluster.md#what-a-cluster-record-holds).

Keep the file with the release, for example at
`releases/<version>/<project>.json`. The name is your choice.
