# strata verify

Make sure that each record agrees with Palette now. For each record, strata
reads the uid and the project from the file, fetches that uid again, and
compares the roots.
The examples use the project `dev`, which holds `aws-stack@1.1.1`, and the cluster
`payments` that runs it.

## What it compares

```mermaid
flowchart LR
  record[("record<br/>uid, project, root")]
  palette["Palette<br/>the object of the uid now"]
  copy["Palette<br/>its copy of the registry"]
  check{"the same<br/>content?"}
  record -- "a profile, a cluster, an edge host, a cluster group" --> palette
  record -- "a pack record" --> copy
  palette --> check
  copy --> check
  check -- "yes" --> ok["OK, exit 0"]
  check -- "no" --> drift["DRIFT, exit 1"]
```

## Check one record

One file whose version did not change prints the full report and the verdict line `OK`, with exit `0`:

```text
{{#include ../output/edited-verify-ok.txt}}
```

## A record that drifted

Here a person changed the published version in place, so the verdict is `DRIFT`, with exit `1`:

```text
{{#include ../output/edited-verify.txt}}
```

## Who changed it

`DRIFT` does not say who changed the object, so `--who` reads each write to it since strata took the record:

```text
{{#include ../output/edited-verify-who.txt}}
```

| Case | What `--who` does |
| --- | --- |
| The source | The audit log of Palette. Palette has who and when. The record has what the content was. |
| The object | The profile, the app profile, the cluster, the edge host, or the cluster group of the record. |
| A line | The time, the actor, the actor type, and the action, oldest first. See [The lines of `--who`](../reference/cases/verify.md#the-lines-of---who). |
| A record that did not drift | Strata reads the log only for a record that drifted. An unchanged record costs no request. |
| Many records | The line of a drifted record ends with the last write. |
| A pack record | Palette keeps no audit log for a pack in a registry. `--who` reads nothing for a pack record. |
| A log that strata cannot read | The verdict stays: see [When strata cannot read the log](../reference/cases/verify.md#when-strata-cannot-read-the-log). |
| A schedule | `verify-report.sh --who` gives the option to the check of each record that did not verify, so the issue of a drifted record lists the writes. See [Name who changed the record](../automation/drift-issues.md#name-who-changed-the-record). |
| Each writer | What the log holds for each writer: [The audit log](../internals/palette/profiles.md#the-audit-log). |

## Check many records

Give two or more files, or a pattern in quotes, and each record gets one line, `OK`, `DRIFT`, or `ERROR`:

```text
{{#include ../output/edited-bulk.txt}}
```

| Case | What strata does |
| --- | --- |
| A pattern | Strata expands the pattern, so it works in any shell or scheduler. |
| A record that strata cannot read or check | An `ERROR` line, and strata checks the other records. |
| The JSON, and the words of a row | See [Many records](../reference/cases/verify.md#many-records). |

## The verdicts

| Verdict | Cause | Exit |
| --- | --- | --- |
| `OK: published version <v> is unchanged since <time>` | The root is the same. | `0` |
| `OK: cluster <c> running <v> is unchanged since <time>` | A cluster record: the cluster runs the recorded release. | `0` |
| `DRIFT: cluster <c> running <v> differs from the copy recorded <time>` | A cluster record: the cluster runs other content now. | `1` |
| `DRIFT: published version <v> differs from the copy recorded <time>` | An edit in place: same uid, same version, other content. [What Palette does](../internals/palette/profiles.md#edits-in-place) names who can change it. See [A published version is edited in place](../use-cases/edited-in-place.md). | `1` |
| `DRIFT: published version <v> now names <v2>: the version recorded <time> was overwritten in place` | The uid holds another version now. | `1` |
| `DRIFT: cluster <c> runs <v>, but uid <uid> now names <version>: the version was overwritten in place` | A cluster record: its profile uid holds another version now. | `1` |
| `DRIFT: cluster <c> runs <v>, but uid <uid> no longer exists` | A cluster record: its profile uid is gone. | `1` |
| `DRIFT: published version <v> was renamed to <name>@<v>` | The uid holds the same version under another name. | `1` |
| `DRIFT: published version <v> no longer exists: uid <uid> is gone from Palette since the record of <time>` | A record of a version that was deleted, such as by a retire. Each pack of the record is `REMOVED`. | `1` |
| `DRIFT: cluster <c> no longer exists: deleted <time>` | A cluster record: Palette deleted the cluster, and keeps its document with the state `Deleted`. Each pack of the record is `REMOVED`. | `1` |
| `DRIFT: edge host <h> no longer exists: uid <uid> is gone from Palette since the record of <time>` | A record of an edge host that Palette no longer has. A cluster group, or a cluster whose document is gone, gets the same verdict. | `1` |
| `OK: pack <name>@<version> in registry <r> is unchanged since <time>` | A pack record: the registry holds the recorded copy. | `0` |
| `DRIFT: pack <name>@<version> in registry <r> differs from the copy recorded <time>` | A pack record: the registry holds other content now. | `1` |
| `DRIFT: <subject> has the content recorded <time>, but macro <m> has another value now` | A record of a version, a cluster, or a cluster group with the digests of its macro values (`snapshot --macros`). Palette gives a macro another value now. The root is the same. | `1` |
| `DRIFT: <subject> has the content recorded <time>, but pack <key> names image <b> now, not <a>` | A pack names another machine image in `imageId` now. The root is the same. See [The OS pack names a new machine image](../use-cases/os-image.md). | `1` |
| `INVALID: Palette marks pack <key> invalid now (<reason>)`, above the verdict | Palette marks a pack of the version invalid now: the registry deleted its tag. It does not change the verdict. See [A registry deletes the tag of a pack](../use-cases/invalid-pack.md). | the exit code of the verdict |
| `UNVERIFIED: <subject> has the content recorded <time>, but pack <key> has no upstream digest, so a change of the archive does not show`. The line ends with `; --allow-no-digest accepts it`. | The content is the same, and a pack from a registry has no digest: an equal root does not show an equal archive for it. Drift wins over this verdict. | `1` |

## More cases

| Case | Page |
| --- | --- |
| The words that a verdict adds, such as the state of a cluster | [The end of a verdict](../reference/cases/verify.md#the-end-of-a-verdict) |
| `--full`, the unified diff of a drift | [The diff of a drift](../reference/cases/verify.md#the-diff-of-a-drift) |
| A record of a draft | [A record of a draft](../reference/cases/verify.md#a-record-of-a-draft) |
| The time of the last change | [When it changed](../reference/cases/verify.md#when-it-changed) |
| The copy of the registry of a pack record | [The sync of the registry of a pack record](../reference/cases/verify.md#the-sync-of-the-registry-of-a-pack-record) |
| A cluster that goes, or a profile with a new name | [The object of the record](../reference/cases/verify.md#the-object-of-the-record) |
| The tiers of a cluster record | [The tiers of a cluster record](../reference/cases/verify.md#the-tiers-of-a-cluster-record) |
| What strata reads for each kind of record | [Each kind of record](../reference/cases/verify.md#each-kind-of-record) |
| An image behind a tag | [What OK does not cover](../reference/cases/verify.md#what-ok-does-not-cover) |
| A push again of a chart under one version | [What OK means for a Helm pack](../reference/cases/verify.md#what-ok-means-for-a-helm-pack) |
| A run on a schedule | `scripts/ci/verify-report.sh` runs `verify` over each record, and keeps one GitHub issue open for each record that drifted. See [Drift issues](../automation/drift-issues.md). |

## What to expect

| Exit | Meaning |
| --- | --- |
| `0` | Each record is unchanged. |
| `1` | A record drifted, or a record is unverified. |
| `2` | Strata could not check a record. |

## Options

| Option | What it does |
| --- | --- |
| No project option | Strata checks each record in the project that the record names. A record from tenant scope has no project, so strata checks it in the configured project. |
| `--project <uid>` or `--project-name <name>` | Checks each record in that project, not in the project of the record. `--project ''` is tenant scope. |
| `--summary` | Prints the summary also for one file, so a script always reads one document shape. |
| `--who` | Names the writes of a drift: see [Who changed it](#who-changed-it). |
| `--allow-no-digest` | Accepts a pack with no upstream digest: see [The end of a verdict](../reference/cases/verify.md#the-end-of-a-verdict). |
| `--full` | Adds the unified diffs, and marks each value that came with the new version of its pack: see [The diff of a drift](../reference/cases/verify.md#the-diff-of-a-drift). |
| `--format markdown` | Writes one table for many files, and the full report for one file. |
| `--json` | Writes [`strata-diff/1`](../reference/documents.md#strata-diff1) for one file, and [`strata-verify-summary/1`](../reference/documents.md#strata-verify-summary1) for many. |
| `--format`, `--compact`, `--color`, `--no-color`, and `-q` (`--quiet`) | The output options that each report command takes: see [Output formats](./index.md#output-formats). |

The help of the command:

```text
{{#include ../output/help-verify.txt}}
```
