# strata same-release

Make sure that two or more records are one release. Strata compares each record
with the next one, in the order that you give. With `--labels` and no ref, it
finds each label that names two or more versions in the projects, and compares
them.

## How it compares

```mermaid
flowchart LR
  dev[("dev.json")]
  test[("test.json")]
  prod[("prod.json")]
  check{"each pair passes?"}
  dev -- "pair 1" --> test
  test -- "pair 2" --> prod
  prod --> check
  check -- "yes" --> zero["exit 0"]
  check -- "no" --> one["exit 1"]
```

Give the records in promotion order, for example `dev.json test.json prod.json`.

## Check a promotion

The projects `dev` and `prod` hold one release, so the pair is `IDENTICAL`, with exit `0`:

```text
{{#include ../output/promote-same.txt}}
```

## A pair that fails

The copies of `aws-stack@1.1.1` in `dev` and `prod` differ, so the pair fails with exit `1`, and each reason names the pack:

```text
{{#include ../output/promote-different.txt}}
```

## Two projects in one run

Give a project for each side, and strata reads each ref in its own project:

```text
{{#include ../output/projects-same.txt}}
```

## Find each label with two contents

With `--labels` and no ref, strata finds each label that names two or more versions in the projects that the key can see:

```text
{{#include ../output/two-contents-labels.txt}}
```

| Part of the output | What it gives |
| --- | --- |
| A line | A label, each uid with its scope or its project, and the result. Each project lists the version of the tenant, and strata counts it one time. |
| `DIFFERENT` | The first reason, in the words of a pair. Each other reason goes on a line under the label, after the uid of its version. |
| The order | Strata compares each version with the first version of the label. A version of the tenant or of the system comes first, and then the versions of the projects, by project name. |

A label is `SAME` when each version is the same release as the first one:

```text
{{#include ../output/projects-labels.txt}}
```

When each label names one version, strata finds no label and exits `0`:

```text
{{#include ../output/labels-none.txt}}
```

`labels[]` in the JSON gives each version with its root, and the result of its compare:

```text
{{#include ../output/labels-json.txt}}
```

## Which pairs pass

| Result | Cause | Passes |
| --- | --- | --- |
| `IDENTICAL` | The roots are equal, and no pack names another machine image. | yes |
| `SAME CONTENT` | The roots differ only by the tag name of a pack build, or by a pack uid that Palette mints. Palette mints the uid of each manifest pack, and the uid of a pack from a registry that it does not sync. A candidate does not have these uids. `mintedUidOnly` in the JSON names each such pack. | yes |
| `REGISTRY MOVE` | The roots differ only by packs from another registry, with the same tag, version, values, manifests, and params. The digest of each moved pack can differ. | only with `--allow registry-move` |
| `RENUMBER` | The roots differ only by the versions of packs, with the same values, manifests, params, and images. The tag, the pack uid, and the digest of each such pack can differ. | only with `--allow renumber` |
| `DIFFERENT` | Any other difference. | no |
| `NO DIGEST` | The pair passes on its roots. A pack from a registry has no upstream digest on one side, so an equal root does not show an equal archive. | only with `--allow no-digest` |

## A release under new version numbers

Without an option, a pair whose packs have only new versions fails, because the version of each pack is in the root:

```text
{{#include ../output/renumber-exact.txt}}
```

`--allow renumber` passes it, and each line of a renumber names the pack, its two versions, and what strata found:

```text
{{#include ../output/renumber-allow.txt}}
```

### The archives of the two builds

| Fact | What strata found in the two archives |
| --- | --- |
| `archive: same files` | The two archives hold the same files. `pack.json` differs only by its `version`, or `Chart.yaml` only by its line `version`. `pairs[].archivesCompared` names the pack. |
| `archive: other files` | Another file differs. The pair fails, and a reason names the file. `pairs[].archivesChanged` names the pack and each file. |
| `archive: not readable` | The file of the pack in the download of a side is no archive, or is not in the download. The pair fails, and a reason names the version and what the file holds. `pairs[].archivesNotReadable` names the pack, the version, and the reason. |
| `archive: not compared` | Palette serves no archive of the pack, or a record is not a published version. `pairs[].archivesNotCompared` names the pack. |

## More cases

| Case |
| --- |
| [The words of a reason](../reference/cases/same-release.md#a-pair-that-fails) |
| [A ref that names its project](../reference/cases/same-release.md#two-projects-in-one-run) |
| [How `--labels` finds a label](../reference/cases/same-release.md#find-each-label-with-two-contents) |
| [A tag name, a manifest pack, and a registry move](../reference/cases/same-release.md#pairs-that-pass) |
| [A renumber with another change](../reference/cases/same-release.md#a-release-under-new-version-numbers) |
| [How strata reads and compares the archives](../reference/cases/same-release.md#the-archives-of-the-two-builds) |
| [A pack names another machine image](../reference/cases/same-release.md#a-pack-names-another-machine-image) |
| [A macro has another value in each project](../reference/cases/same-release.md#a-macro-has-another-value-in-each-project) |
| [A masked value](../reference/cases/same-release.md#a-masked-value) |

## What to expect

| Exit | Meaning |
| --- | --- |
| `0` | Each pair passes. With `--labels`, each label is one release. |
| `1` | A pair fails. With `--labels`, the versions of a label are not one release. |
| `2` | Strata could not read a record. With `--labels`, strata could not read a project or a version. |

## Options

| Option | What it does |
| --- | --- |
| A ref | A snapshot file, a profile uid, `<name>@<version>`, `<name>@latest`, a cluster, or `pack:<name>@<version>`. A record file sends no request. [Refs](../reference/refs.md) lists each form. |
| `--project <uid>` or `--project-name <name>` | Reads each ref in that project, in place of the configured project. `--project ''` is tenant scope. |
| `--project-a` or `--project-name-a` | Gives the project of the first ref. These flags take two refs, and the flag of a side has priority over `--project`. See [Environments in the projects of one tenant](../use-cases/projects.md). |
| `--project-b` or `--project-name-b` | Gives the project of the second ref. |
| `--labels` | Finds each label with two contents. It takes no ref, and it refuses `--project` and the flags of a side. With `--labels`, each `--project-name` names a project to search. Without `--labels`, strata refuses a second `--project-name` with `usage`, before any request. |
| `--allow` | Accepts a difference of [Which pairs pass](#which-pairs-pass), also with `--labels`. It takes more than one value: `--allow registry-move --allow no-digest`. With `renumber`, strata reads the archives from Palette: see [Where strata reads the archives](../reference/cases/same-release.md#where-strata-reads-the-archives). |
| `--json` | Writes [`strata-chain/1`](../reference/documents.md#strata-chain1). |
| `--format`, `--compact`, `--color`, `--no-color`, and `-q` (`--quiet`) | The output options that each report command takes: see [Output formats](./index.md#output-formats). |

The help of the command:

```text
{{#include ../output/help-same-release.txt}}
```
