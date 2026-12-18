# The everyday loop

Palette builds a cluster from a published profile version. After a team approves
a version, its content can still change, and its name and number stay the same.
Strata keeps a copy of the approved content in your repository, and it tells you
when Palette holds something else.

## When to use strata

Start from the question that you have.

| Your question | What answers it |
| --- | --- |
| Is this cluster healthy? Is it behind its profile? Who changed this object? | Palette: [health alerts](https://docs.spectrocloud.com/clusters/cluster-management/health-alerts/), [update notifications](https://docs.spectrocloud.com/profiles/cluster-profiles/modify-cluster-profiles/update-cluster-profile/), and [the audit log](https://docs.spectrocloud.com/audit-logs/). |
| How do I publish a version, or build or upgrade a cluster? | Palette, through your pipeline or [the Terraform provider](https://registry.terraform.io/providers/spectrocloud/spectrocloud/latest/docs). Strata does none of this. |
| What does this change do to my clusters, before I merge it? | `strata compare`. It names each pack that changes, and the impact, such as a repave. |
| Does Palette still hold what we approved? | `strata verify`. |
| Does this cluster run the release that we approved? | `strata compare`. |
| Do `dev` and `prod` hold one release? | `strata same-release`. |
| Can Palette build this cluster? | `strata preflight`, before the build starts. |
| Do I want these answers all day, on a page, with the name of the person who made a change? | [The observer](./automation/observer.md). It runs `verify`, `snapshot`, `compare`, and `behind` on a timer. |
| Which digest does each tag run as on this cluster? | [The observer](./automation/observer.md#the-pods-of-the-cluster), with the optional read of the pods. |
| Do I want a message in a channel of my team when a finding opens? | [The observer](./automation/observer.md#alerts), with the optional alerts. |

**You can write this check yourself, but a comparison of names is not enough.**
A name and a number stay when the content changes. So the check must mask each
password, put the content in one order, hash it, and keep the copy. It must also
say what changed, and what the change does to a cluster. Strata is that part of a
pipeline.

[Where each part belongs](./boundary.md) says what Palette does, and what strata
adds. [Bring your own pipeline](./internals/sample-pipeline.md) says where strata
fits in your pipeline, and what each exit code means.

## The loop

Each box is a step of a change, with the check of strata at that step. Strata
runs in your pipeline and at your terminal. It reads Palette and writes files. It
publishes nothing and deletes nothing, so each write stays in your pipeline.

```mermaid
flowchart LR
  pr["A pull request<br/>compare: what changes"]
  merge["The merge<br/>the merge gate"]
  publish["The publish<br/>same-release"]
  move["The move of a cluster<br/>compare --repave"]
  night["Each night<br/>verify and behind"]
  observer["The observer<br/>the same checks all day"]
  pr --> merge --> publish --> move
  publish -- "the records" --> night
  night -- "an issue" --> pr
  publish -. "the records" .-> observer
```

## Start from nothing

Add one part at a time. Each part works alone, so you can stop after any step
and keep what you have. The order starts with the part that you see on each change.

<div class="playground-demo">

`just playground quickstart` serves a tenant on this machine, with no key and no
cost. It holds the names below, so you can do steps 1 and 2 with no Palette account.

</div>

### 1. Connect to your tenant

After the [install](./install.md), give the key and the project, as [Configure](./configure.md) says:

```bash
export PALETTE_API_KEY=...        # the API key
strata list projects              # test the key: the projects that it can see
export PALETTE_PROJECT=dev        # one name from that list
strata list                       # the refs in that project
```

### 2. Record what you run today

Record the release of each project with your names from `strata list`, and commit the record:

```bash
# no command here changes Palette
mkdir -p releases
strata snapshot aws-stack@1.1.0 -o releases/dev.json   # the content and its root
git add releases && git commit -m "Record the release of dev"

strata verify releases/dev.json                     # exit 1 when somebody changes it
strata compare releases/dev.json cluster:payments   # does the cluster run it?
```

### 3. Comment on each pull request

Add [the job `comment`](./automation/jobs.md#the-comment-on-each-pull-request), and see its comment first:

```bash
scripts/ci/pr-comment.sh releases/dev.json aws-stack@1.1.1 --dry-run   # posts nothing
```

### 4. Check each night

Add [the job `verify`](./automation/jobs.md#the-check-each-night) with `version-labels: true`, and see its two checks first:

```bash
scripts/ci/verify-report.sh 'releases/**/*.json' --dry-run   # opens no issue
strata same-release --labels      # each label with two or more versions in the projects
```

### 5. Add each gate when you need it

| Add this when | The job of the same file, or the command | Read |
| --- | --- | --- |
| A merge must stop when Palette changed after the review, or when a pin moves back. | the job `gate`, as a required check | [The merge gate](./automation/merge-gate.md) |
| A publish must hold the content that the reviewer read. | `strata same-release`, after the publish | [Review a change before you publish it](./use-cases/review.md) |
| You copy a release to `prod`. | the job `promote-gate` | [Promote a release to another project](./use-cases/promote.md) |
| You delete old versions. | the job `retire-gate` | [Retire a version](./use-cases/retire.md) |
| You want an issue when a pack that you pin has a newer version. | the job `upstream` | [Upstream issues](./automation/upstream-issues.md) |
| A build fails late, after the work in the cloud starts. | the job `preflight` | [Can Palette build this cluster?](./use-cases/stop-a-build.md) |
| You want the answers all day on a page, between two night jobs. | the observer, and `observer-records.sh` in the publish step | [The records of each version](./automation/observer.md#the-records-of-each-version) |

## A day of work

### In the morning

Most days are quiet, but this morning one record drifted, and [What to do](./use-cases/edited-in-place.md#what-to-do) gives the choices:

```text
{{#include output/loop-nightly.txt}}
```

### You change a profile

You open a pull request with a candidate, and the job posts one comment with this result line:

```text
{{#include output/loop-review.txt}}
```

### You merge

The merge gate checks the records after the merge, and stops it when Palette changed after the review:

```text
{{#include output/loop-merge.txt}}
```

### The pipeline publishes

Your pipeline publishes the candidate, records the published version, and asks if that is what the reviewer read:

```text
{{#include output/loop-publish.txt}}
```

### You move a cluster

Before the move, ask Palette if the move replaces the nodes:

```text
{{#include output/loop-ask-repave.txt}}
```

## See all of it

[One change, start to end](./walkthrough.md) follows one change through each step,
with the output of each command and a playground for each step.
[The jobs of the loop](./automation/jobs.md) gives each job and its command, for
the person who writes the pipeline, and the commands of the days with no job.
