# The report

The report as a document for a job, and as files on disk for a person who did
not run the command. [strata preflight](../preflight.md) gives the exit codes
and the options, and [More cases](../../reference/cases/preflight.md#the-report)
gives the other cases.

## The report as JSON

[JSON documents](../../reference/documents.md#strata-preflight1) lists each field.
`strata preflight --schema report` prints the JSON Schema.

Each rule that applies has one entry, with its verdict, its messages, its reproduce lines, and the confidence of its runs:

```text
{{#include ../../output/preflight-json.txt}}
```

The summary gives the counts of the run, and each line of the section scorecard gives the same counts:

```text
{{#include ../../output/preflight-json-summary.txt}}
```

## The report on disk

`--out DIR` writes the report in three forms:

```text
{{#include ../../output/preflight-out.txt}}
```

`--world` also writes `world.json` and `entity.json`, and here they hold the value `team-payments` of the variable `platform_owner`:

```text
{{#include ../../output/preflight-out-values.txt}}
```

| File | What it holds |
| --- | --- |
| `report.md`, `report.json`, `report.html` | The results, their messages, and the reproduce lines. `report.html` is one page with the scorecard, for a person who did not run the command. The message of a check of Palette holds the code and the message of the answer of Palette. A message holds a mark in place of each value of a variable of the entity: see [The values in a message](#the-values-in-a-message). |
| `entity.json` | The body of the create. For a file, it is the body in the file, merged with the change when the command has one. For `cluster:UID`, strata makes the body from the cluster. Strata replaces no field of this file. |
| `world.json` | The [world document](../../reference/preflight-rules.md#the-world-document) that each rule reads, and with `--watch` the last reading. It holds each value of a variable. Strata writes `<redacted>` in place of each field that holds a credential, such as `secretKey`, `clientSecret`, or `password`, and in place of `externalId`. |

For `cluster:UID`, Palette gives the value of a variable that is not sensitive,
and a mask in place of a sensitive value. So the two files hold the mask of a
sensitive variable, and the value of each other variable. See
[A cluster as Palette holds it](./tiers.md#a-cluster-as-palette-holds-it).
A pack value can hold a secret too, and so can a record: see
[Where to keep a record](../snapshot/profile-version.md#where-to-keep-a-record).

> **Give `--world` only when each person who can read the folder can see the
> values of the variables.** A job keeps the folder as an artifact, and each
> reader of the job can download it. See
> [The files of the job](../../automation/preflight.md#the-files-of-the-job).

## The values in a message

Palette can quote the value of a cluster variable in a refusal, such as
`K8SCidrOverlap`: see
[The variables of the body](../../internals/palette/validate-routes.md#the-variables-of-the-body).
So strata writes a mark in place of each value of a variable of the entity, in
each message of the report. The mark names the variable, such as
`[value of pod_cidr]`. Each form of the report has the mark: the terminal, the
markdown, the JSON, and the HTML. The values of the entity before a change get
a mark too.

To see a value, give `--world` and read `entity.json`. In a row of the markdown
table, strata writes a `\` before each bracket of the mark, as
`\[value of pod_cidr\]`: see
[The markdown comment](../../reference/formats.md#the-markdown-comment).
[More cases](../../reference/cases/preflight.md#the-values-in-a-message) gives
the rules of the mark.
