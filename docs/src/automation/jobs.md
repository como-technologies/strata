# The jobs of the loop

This page is for the person who writes the pipeline. It says how to add each job of
[the everyday loop](../loop.md), and gives the command of each job and the page that
describes it.

## Add the jobs one at a time

[Start from nothing](../loop.md#start-from-nothing) adds one job at each step. Each
job is in one file,
[`examples/ci/github/strata.yml`](https://github.com/como-technologies/strata/blob/main/examples/ci/github/strata.yml).

### The comment on each pull request

Add this job first. It shows what a change does when a person reviews it. It reads
Palette and writes one comment, and it blocks nothing.

1. Copy
   [`examples/ci/github/strata.yml`](https://github.com/como-technologies/strata/blob/main/examples/ci/github/strata.yml)
   to `.github/workflows/strata.yml`. For GitLab, see [GitLab CI](./gitlab.md).
2. Keep the job `comment`, and delete the other jobs. Each step of
   [Start from nothing](../loop.md#start-from-nothing) puts a job back.
3. Set `a` to the record of your default branch, and `b` to what the pull request
   proposes. `b` is a candidate file. It is a version in Palette when your pipeline
   publishes each pull request as a version, as
   [the sample pipeline](../internals/sample-pipeline.md#the-candidate-merge-request)
   does.
4. Set the secrets that the top of the file names, such as `PALETTE_API_KEY`.

The script with `--dry-run` reads Palette and posts nothing. Each pull request then
gets one comment, with each pack that changes and its impact. See
[Pull request comments](./pr-comments.md).

### The check each night

A pull request shows the changes that go through a review. This job finds the
others, such as an edit in place.

1. Keep the job `verify` and the `schedule` in the same file.
2. Remove the comment mark from `version-labels: true` in the job `verify`. On
   GitLab, set `STRATA_VERSION_LABELS` to `"true"`.

The script with `--dry-run` and `strata same-release --labels` read Palette, and
they open no issue. The job keeps one open issue for each record that drifted. It
closes the issue when the record passes again. See [Drift issues](./drift-issues.md).

With `version-labels: true`, the job also fails when one label holds two
contents. Such a label names two or more versions in the projects, and they are
not one release. An edit in place of one copy is such a case, and so is a copy
of a version of the tenant in a project. The key must list the projects of the
tenant. See
[Find each label with two contents](../commands/same-release.md#find-each-label-with-two-contents).

## The jobs and their commands

Each row gives the command of a job and the page that describes it.

| When | Who | The question | What runs | Page |
| --- | --- | --- | --- | --- |
| A change | the author, in a pull request | Does Palette accept the packs? What does this change do to the clusters? | `snapshot --from-candidate --validate`, then `pr-comment.sh`: `snapshot --from-candidate` and `compare` | [Review a change](../use-cases/review.md) |
| The merge button | the merge gate | Do the records after the merge still hold? | `merge-gate.sh` | [The merge gate](./merge-gate.md) |
| The publish | the pipeline of the team | Does Palette hold what the reviewer approved? | `snapshot`, then `same-release` | [Review a change](../use-cases/review.md) |
| The publish | the pipeline of the team | Does the cluster hold the records that the team approved? | `observer-records.sh --revision`, then `kubectl replace` | [The observer](./observer.md#install-with-kubectl) |
| The move of a cluster | the pipeline of the team | Does the move repave the nodes? Does Palette accept the packs? | `compare cluster:<name> <version> --repave` and `--validate`, and `pr-comment.sh --repave` on the pull request of the move | [Ask Palette if the change repaves](../commands/compare/repave.md), [Ask Palette if it accepts the packs](../commands/compare/validate.md) |
| A promotion | a person, on demand | Do the projects hold one release? | `same-release` | [Promote a release](../use-cases/promote.md) |
| Before a build | the pipeline, and the person who writes the cluster | Can Palette build this cluster? | `preflight`: the static tier on the pull request, with `pr-comment.sh --preflight` for its comment, the live tier before the build, and the watch during it | [Can Palette build this cluster?](../use-cases/stop-a-build.md) |
| Each night | a scheduled job | Did a version change under its record? | `verify-report.sh`, and `--who` for the writer of a change | [Drift issues](./drift-issues.md) |
| Each night | a scheduled job | Which clusters are the fleet? | `snapshot filter:<name> --dir --prune` | [Find the fleet](../use-cases/fleet.md) |
| Each night | a scheduled job | Does the registry have newer versions of what we pin? | `upstream-report.sh` | [Upstream issues](./upstream-issues.md) |
| An incident | a person at a terminal | Who carries this pack, who runs it, what changed, and who changed it? | `list --pack`, `consumers`, `compare`, `verify --who` | [Find the profiles that carry a pack](../use-cases/find-a-pack.md) |
| The end of a version | a person, on demand | Does anything still use it? | `consumers` | [Retire a version](../use-cases/retire.md) |
| A note of an unknown value | a person, on demand | Which values of Palette does this release not know? | `report`, `report --link`, and `report --sent`; `STRATA_REPORT=1` in the job for the send | [Palette gives a value that strata does not know](../use-cases/unknown-value.md) |

## The commands of some days

Some days need a command and no job.

| What happens | What you run | Read |
| --- | --- | --- |
| You copy the release to `prod`. | `strata same-release releases/dev.json releases/prod.json` | [Promote a release to another project](../use-cases/promote.md) |
| You ask if `dev` and `prod` hold one release now, with no record. | `strata same-release project:dev/<name>@<version> project:prod/<name>@<version>` | [Environments in the projects of one tenant](../use-cases/projects.md) |
| Your pipeline publishes the same content under its final numbers. | `strata same-release --allow renumber releases/rc.json releases/final.json` | [A release gets new version numbers](../use-cases/renumber.md) |
| You write a new cluster. | `strata preflight cluster.json --cloud eks` | [Can Palette build this cluster?](../use-cases/stop-a-build.md) |
| A pack has a security fault. | `strata list --pack <name>`, then `strata consumers <name>@<version>` | [Find the profiles that carry a pack](../use-cases/find-a-pack.md) |
| You delete an old version. | `strata consumers <name>@<version>` | [Retire a version](../use-cases/retire.md) |
| A job writes a note about a value that strata does not know. | `strata report` | [Palette gives a value that strata does not know](../use-cases/unknown-value.md) |

