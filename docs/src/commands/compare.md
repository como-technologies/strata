# strata compare

`strata compare A B` says what changed between two refs, and the impact of the
change on the clusters. A side is a profile version, a record, a candidate, a
cluster, or a pack version of a registry. The two sides can be of different
kinds.

## What compare reads

```mermaid
flowchart LR
  A["Side A: a version, a record,<br/>a candidate, a cluster, or a pack"] --> C["strata compare"]
  B["Side B: a ref of any of these kinds"] --> C
  C --> R["The report: the roots,<br/>each changed pack, and its impact"]
  C -. "--repave or --validate" .-> P["Palette answers<br/>for the cluster side"]
  P -.-> R
```

| Page | What it holds |
| --- | --- |
| [Two versions](compare/versions.md) | What changed between two profile versions, and the impact. It also gives `--full`, the images of a pack, a version that replaces nodes, the checks of a move, and a renumber. |
| [Two clusters](compare/clusters.md) | The tiers of two clusters, the update that waits, a profile version against a cluster, and a cluster group against a member. |
| [Ask Palette if the change repaves](compare/repave.md) | `--repave`: the answer of Palette for one cluster, beside the level of the table. |
| [Ask Palette if it accepts the packs](compare/validate.md) | `--validate`: Palette checks the packs of the change on one cluster. |
| [A pull request comment and a script](compare/scripts.md) | `--format markdown` for a pull request, and `--json` for a job. |
| [What changed between two pack versions](../use-cases/pack-versions.md) | Two pack refs. A pack ref and a profile version compare the layer of that pack alone: see [Compare a pack version with its layer in a profile](../use-cases/pack-versions.md#5-compare-a-pack-version-with-its-layer-in-a-profile). |
| [More cases](../reference/cases/compare.md) | Two sides in two projects, the notes of the report, and the other cases of each page. |

## Compare two identical refs

The examples use the project `dev`, which holds the versions 1.0.0, 1.1.0,
1.1.1, and 1.1.2 of `aws-stack`. Version 1.1.2 is 1.1.1 with one changed value.

Two refs to one version give `IDENTICAL`, and exit `0`:

```text
{{#include ../output/compare-identical.txt}}
```

## What to expect

| Case | What to expect |
| --- | --- |
| `strata A B` | The same as `strata compare A B`. |
| The exit code | The help below gives each exit code. |
| Two clusters on one release, with other values, tiers, or labels | The root covers the release, so the exit code does not change: see [Two clusters](compare/clusters.md#compare-two-clusters-by-more-than-the-release). |
| A cause of the result | A `note` line after `root`: see [Notes in the report](../reference/cases/compare.md#notes-in-the-report). |

## Options

The help of the command:

```text
{{#include ../output/help-compare.txt}}
```

| Option | What it does | Page |
| --- | --- | --- |
| `--full`, `--no-comments` | Adds the unified diffs, and omits the lines of comments from them. `--full` also marks each value that came with the new version of its pack. | [See the full diff](compare/versions.md#see-the-full-diff) |
| `--repave` | Asks Palette if the change repaves the cluster side. | [Ask Palette if the change repaves](compare/repave.md) |
| `--validate` | Asks Palette if it accepts the packs of the change on the cluster side. | [Ask Palette if it accepts the packs](compare/validate.md) |
| `--project`, `--project-name`, `--project-a`, `--project-name-a`, `--project-b`, `--project-name-b` | Reads the sides, or one side, in that project. | [Two sides in two projects](../reference/cases/compare.md#two-sides-in-two-projects) |
| `--format`, `--json`, `--compact`, `--color`, `--no-color`, `-q` (`--quiet`) | The output options of each report command. | [Output formats](./index.md#output-formats) |
