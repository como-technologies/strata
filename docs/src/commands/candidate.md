# strata candidate

`strata candidate <ref>` writes a candidate file from a profile version that
Palette already has. A candidate file holds the content of a profile version as
YAML, in your repository, before Palette has it. Strata does not publish a
candidate, and strata never writes to Palette: your pipeline publishes the
version.

## What a candidate file is for

```mermaid
flowchart LR
  F["The candidate file,<br/>in a pull request"] --> S["snapshot --from-candidate:<br/>the root of the version to come"]
  S --> C["compare: each layer that<br/>changes, and the impact"]
  S --> V["--validate: does<br/>Palette take it?"]
  F --> P["Your pipeline publishes"]
  P --> R["snapshot of the<br/>published version"]
  S --> SR["same-release: exit 0<br/>says one release"]
  R --> SR
```

| Why | How |
| --- | --- |
| To review a change before the version exists | `snapshot --from-candidate` gives the root of the version to come. `compare` names each layer that changes, with the impact: see [Review a change before you publish it](../use-cases/review.md). |
| To learn whether Palette takes the version | The roots tell you what the version is after the publish, and not whether Palette takes it: see [Ask Palette before you publish](#ask-palette-before-you-publish). |
| To keep the version in git | With `--files-dir`, a change to one value is a change to one line, with an author and a reason. |
| To prove that Palette has the release you approved | Record the published version. Then `strata same-release candidate.json published.json` exits `0` when the two are one release. |

A profile version is a stack of packs with their values, and the variables of
the profile. A person reads and edits the file. A [record](./snapshot.md) holds
the same version as hashes, which a machine compares.
[The candidate file](../reference/candidate-file.md) gives each field, and
[Write one from your own source](../reference/candidate-file.md#write-one-from-your-own-source)
gives the next file after this first one.

## Write a candidate file

Here strata writes `aws-stack@1.1.1` of the project `dev`, with the values of each layer and each manifest in a file:

```text
{{#include ../output/candidate-write.txt}}
{{#include ../output/candidate-files.txt}}
```

The file pins the tag and the registry uid of each layer, and carries the values, the params, the manifests, and the variables:

```text
{{#include ../output/candidate-yaml.txt}}
```

## Build the snapshot of a candidate

Strata finds each pack in its registry, and builds the documents that Palette gives for a published profile with that content:

```text
{{#include ../output/candidate-snapshot.txt}}
```

The file comes from the published 1.1.1, so its root equals the root of that version:

```text
{{#include ../output/candidate-published.txt}}
{{#include ../output/candidate-same.txt}}
```

## Ask Palette before you publish

```mermaid
flowchart LR
  C["snapshot --from-candidate --validate:<br/>three routes of the create"] --> N["GET /v1/clusterprofiles/validate/name:<br/>the name and the version"]
  C --> I["POST /v1/clusterprofiles/import/validate:<br/>the names of the packs and the manifests,<br/>a repeat of each, a disabled pack"]
  C --> K["POST /v1/clusterprofiles/validate/packs:<br/>the values, the manifests, the dependencies,<br/>a disabled pack, and the limits"]
  N --> A["palette accepts, and the record,<br/>or one line for each error, and exit 2"]
  I --> A
  K --> A
```

With the new version 1.2.0, Palette takes the name, and the check of the packs refuses a dependency:

```text
{{#include ../output/candidate-validate-refuses.txt}}
```

When Palette takes the packs, strata writes the record and the line `palette    accepts`, and the record holds the answer in `source.paletteValidation`:

```text
{{#include ../output/candidate-validate-accepts.txt}}
```

## What to expect

| Case | What to expect |
| --- | --- |
| The ref | A profile uid, `<name>@<version>`, `<name>@latest`, or a profile record. Each of the first three takes `@draft`, which writes the draft of the version, before its publish: see [Review a draft before its publish](../use-cases/draft.md#3-record-the-draft-that-the-reviewer-approves). |
| A cluster, edge host, cluster group, app profile, or pack ref | The error `profile-ref-required`. A pack is one layer of a profile version, a cluster holds a copy of one, and an app profile has tiers and no packs. |
| `--validate` | No request changes anything, and Palette holds no profile after the requests: see [The validate routes](../internals/palette/validate-routes.md#get-v1clusterprofilesvalidatename). The key needs the permission to create a profile: the import validate route checks it. |
| A refusal of `--validate` | Exit `2` with `palette-refuses` when Palette refuses the name, the version, or the packs, and no record. A line names the code of Palette, the pack, and the message of Palette. Fix the candidate, and ask again. |
| An accept of `--validate` | The answer does not change the root. A pipeline that publishes from the candidate can run this step first, and stop on exit `2`. |
| The exit | `0`, or `2` on an error. |
| Other refusals, and a version that Palette holds | See [More cases](../reference/cases/candidate.md). |

## Options

The help of the command:

```text
{{#include ../output/help-candidate.txt}}
```

| Option | What it does |
| --- | --- |
| `-o` (`--output`) | Writes the candidate file. Without it, the file goes to standard output. |
| `--files-dir` | Puts the values of each layer and each manifest in a file. It needs `-o`. |
| `--project`, `--project-name` | Reads the version in that project, in place of the configured project. `--project ''` is tenant scope. A record file sends no request. |
| `-q` (`--quiet`) | Drops the progress messages. |
