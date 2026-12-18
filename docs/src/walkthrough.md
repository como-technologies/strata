# One change, start to end

This page follows one team through one change, with the output of each command.
Read [The everyday loop](./loop.md) first: it says when to use strata, how to
start, and what a normal day holds.

<div class="playground-demo">

`just playground loop-1` serves the tenant of steps 1 and 2 on this machine, with no key and
no cost. A later seed serves a later state:

| Seed | The tenant | The steps |
| --- | --- | --- |
| `just playground loop-2` | after the publish in `dev` | 3 and 4 |
| `just playground loop-3` | after the promotion, with the cloud account of `prod` and its validate routes | 5 |
| `just playground loop-4` | Palette finds no fault in the fixed body | the fix of 5, and the fleet of 6 |
| `just playground loop-5` | after an edit in place of `aws-stack@1.1.0` in `prod`, through the API | the rest of 6, 7, and 8 |

</div>

## Each step at a glance

Each row is one thing that you do, and what strata tells you then.
[The jobs and their commands](./automation/jobs.md#the-jobs-and-their-commands) gives
the command and the page of each job.

| You do this | Strata tells you | Where it runs |
| --- | --- | --- |
| You open a pull request that changes a profile | What changes in each pack, and its impact level, such as a repave. Palette says if it accepts the packs. | the pull request |
| You merge | When Palette changed after the review, or the merge moves a pin back, the gate fails, and the merge stops. | the merge gate |
| The pipeline publishes the version | The job fails when Palette holds other content than you reviewed. | the publish job |
| You move a cluster to the version | Palette says if the move replaces the nodes, before the move. | the pull request of the move |
| You copy the release to `prod` | The job fails when `prod` holds other content than `dev`. | the promotion gate, on demand |
| You write a new cluster | The pull request says why Palette cannot build it, before the build. | the pull request, and the pipeline before the build |
| Each night, with no person at work | An issue opens for a change outside a review, or for a newer pack version. | the jobs of the night |
| A pack has a security fault | Each profile and each cluster that carries the pack, what changed, and who changed it. | a person at a terminal |
| You delete an old version | The gate stays closed while a cluster or a template uses it. | the retire gate, on demand |
| A job writes a note about a value that strata does not know | The value, the route that gave it, and a link that opens an issue of strata. Strata sends nothing unless you choose the send. | a person at a terminal, on the machine of the job |
| You want the answers all day, between two nights | A page shows a change in Palette, who made it, whether the cluster took it, and which pins have newer versions. | the observer, in the cluster |

The chart shows the steps of one change. An issue of the night leads to a pull
request.

```mermaid
flowchart TB
  subgraph you["You, in a pull request"]
    pr["Change a profile:<br/>a comment shows what changes"]
    move["Move a cluster:<br/>Palette says if the move replaces the nodes"]
    newc["Write a new cluster on the release:<br/>can Palette build it?"]
  end
  subgraph pipe["Your pipeline"]
    merge["The merge:<br/>Palette is the same as in the pull request"]
    make["The version in Palette:<br/>the content that you reviewed"]
    prod["The copy to prod:<br/>prod holds what dev holds"]
  end
  subgraph night["Each night"]
    drift["A change outside a review:<br/>an issue"]
    newer["A newer pack version:<br/>an issue"]
  end
  pr --> merge --> make --> move
  make --> prod --> newc
  make --> drift --> pr
  make --> newer --> pr
```

Strata sends nothing about your tenants, unless a person chooses the send, with
`STRATA_REPORT=1` or a yes to its one question. See
[What strata can report](./reference/report.md).

## One change, from the pull request to the retire

The tenant has the projects `dev` and `prod`. Each runs `aws-stack@1.0.0` on a
cluster `payments`, and the cluster in `prod` has the label `env=prod`. In `dev`,
`payments` also runs three add-on profiles. The saved tag
filter `production` selects that label. The repository of the team has `main`,
with a record of each project.

### 1. The change

A developer writes `aws-stack@1.1.0`, which Palette does not hold yet, as a candidate, and [asks Palette](./commands/candidate.md#ask-palette-before-you-publish) if it accepts the packs:

```text
{{#include output/loop-candidate.txt}}
```

The job of the pull request compares the candidate with the record of `dev`, and posts the comment:

```text
{{#include output/loop-review.txt}}
```

### 2. The merge

The merge gate answers for the records after the merge, not for the branch when somebody opened it:

```text
{{#include output/loop-merge.txt}}
```

### 3. The publish

The pipeline publishes the candidate, records the version, and asks if it is the version that the reviewer read:

```text
{{#include output/loop-publish.txt}}
```

`behind` names the newer version of the release of `dev`, and `bump to` says what the move changes:

```text
{{#include output/loop-behind-profile.txt}}
```

Each pin of the release that is behind names the profile version that carries a newer version of its pack:

```text
{{#include output/loop-behind-carrier.txt}}
```

Palette holds the version now, so the pipeline asks it if the move of `payments` [repaves the nodes](./commands/compare/repave.md), and if it [accepts the packs](./commands/compare/validate.md):

```text
{{#include output/loop-ask-repave.txt}}
{{#include output/loop-ask-validate.txt}}
```

With `--repave`, the [comment](./automation/pr-comments.md#ask-palette-if-the-change-repaves) on the pull request of the move gives the answer of Palette, and the label follows it:

```text
{{#include output/loop-ask-repave-comment.txt}}
```

`dev` moves `payments` to the new version, and the cluster runs it:

```text
{{#include output/loop-cluster.txt}}
```

### 4. The promotion

`prod` gets the version, and the promotion gate asks whether the two projects hold one release:

```text
{{#include output/loop-promote.txt}}
```

### 5. Before a build

`prod` builds a new cluster, `ledger`, on the release, from the body of the create in `cluster.json`:

```text
{{#include output/loop-body.txt}}
```

The static tier needs no key, so the pull request runs it:

```text
{{#include output/loop-preflight-static.txt}}
```

[`pr-comment.sh --preflight`](./automation/preflight.md#the-report-as-a-comment) posts the report as a comment of its own, and updates it on each push:

```text
{{#include output/loop-preflight-comment.txt}}
```

Before the build, the live tier asks the validate routes, and Palette refuses the worker pool: one `t3.xlarge` has fewer cores than the packs need:

```text
{{#include output/loop-preflight-live.txt}}
```

The fix is a second worker, so the team changes the file and asks again:

```text
{{#include output/loop-preflight-fix.txt}}
{{#include output/loop-preflight-clean.txt}}
```

| Check | Result |
| --- | --- |
| `instance-offering`, `iaas-pod-identity` | They pass: the type, its zone, and the key pair of the body are correct. |
| `--strict` | It counts each probe, so the refusal of Palette makes the exit `1`. |
| `OK` | The pipeline builds the cluster on exit `0` only. [Can Palette build this cluster?](./use-cases/stop-a-build.md) gives the rest. |

### 6. The night

The night job records each cluster that the filter `production` selects, so the fleet comes from Palette:

```text
{{#include output/loop-fleet.txt}}
```

The scheduled verify finds the edit in `prod`, and keeps one issue open for it:

```text
{{#include output/loop-nightly.txt}}
```

The step of the labels fails too, because the two copies of `aws-stack@1.1.0` are not one release now:

```text
{{#include output/loop-labels.txt}}
```

`--who` adds who wrote the change, from the audit log of Palette:

```text
{{#include output/loop-who.txt}}
```

With `--who`, [the scheduled job](./automation/drift-issues.md#name-who-changed-the-record) lists the writes in the issue:

```text
{{#include output/loop-nightly-who.txt}}
```

The other night job opens [an issue](./automation/upstream-issues.md) for each pin that the registry has passed, and asks Palette about each move:

```text
{{#include output/loop-upstream.txt}}
```

### 7. The incident

A pack has a security problem, so a person asks which versions carry it in each project, and which clusters run them:

```text
{{#include output/loop-incident.txt}}
{{#include output/loop-consumers.txt}}
```

### 8. The retire

Nothing runs `aws-stack@1.0.0` now, so the retire gate is open:

```text
{{#include output/loop-retire.txt}}
```

## A value that strata does not know

Palette can add a value to a closed set between two runs of the loop. Each job then
keeps its exit code, and writes one note: see
[Palette gives a value that strata does not know](./use-cases/unknown-value.md).

<div class="playground-demo">

`just playground unknown-value` serves a tenant with such a value.

</div>

## Palette behavior

The live run of `just live-loop` runs this loop end to end against a tenant, with the
records in a git repository, and a read of the log of the unknown values.
[The live example](./development/live-example.md) names each step that it covers, and
[What the live example verifies](./development/live-runs.md#loopsh) gives each check.
