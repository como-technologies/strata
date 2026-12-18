# Drift issues

`scripts/ci/verify-report.sh` runs `strata verify` over the records. It keeps one
open issue on the code host for each record that drifted, that is unverified, or
that strata could not check. Its other half, the pins that a newer version of the
registry replaces, is [Upstream issues](./upstream-issues.md).

```bash
scripts/ci/verify-report.sh 'releases/**/*.json' 'runs/*.json'
```

| Run | Issue |
| --- | --- |
| The first run that finds a record drifted | Opens an issue with the `verify` report. |
| Each later run while the record drifts | Updates that issue. |
| The first run where `verify` passes on the record again | Closes the issue with a comment. |

The script finds the issue of a record by a marker on the first line of its
body: `<!-- strata-verify: <path> -->`. It reads only the open issues with the
label `strata-drift`. It does not touch the issues of records that you did not
give.

The title of the issue of a record that drifted or is unverified names the
record as the heading of `compare` does. So does the comment of its close. The
script reads these words from `records[].subject` of the summary. So the issue
of a cluster that runs four profiles names `4 profiles on cluster <name>`.

The marker writes each `&`, `<`, and `>` of the path as an entity. So a `-->`
in a path cannot end the comment. Each body and each comment shows the names
and the versions of the record as text, as
[the markdown comment](../reference/formats.md#the-markdown-comment) does. The
path is in a code span, with a fence longer than each run of backticks in it.

## Try it first

`--dry-run` prints each issue body and the action, and calls no host:

````text
{{#include ../output/edited-report.txt}}
````

## Name who changed the record

`--who` adds who changed a record that drifted. The script passes the option to
the check of each record that did not verify. The issue then lists each write in
the audit log of Palette since the record, with the time and the actor. Here the
issue of an edited version names the person who edited it:

````text
{{#include ../output/edited-report-who.txt}}
````

The first check reads every record and gets no `--who`. Only a record that did
not verify has an issue. See
[Who changed it](../commands/verify.md#who-changed-it), and
[The audit log](../internals/palette/profiles.md#the-audit-log) for what Palette
logs.

When the key cannot read the audit log, the issue keeps the verdict. It has the
line `who: not read: <the error>` in place of the writes, and the exit status is
that of a check without `--who`. The error gives the status, then the code and the
message of Palette: see
[When strata cannot read the log](../reference/cases/verify.md#when-strata-cannot-read-the-log).

## Exit status

The script handles the issues, then exits like `verify`:

- `0` when each record is unchanged.
- `1` when a record drifted or is unverified.
- `2` when a record could not be checked.

An unverified record holds a pack with no upstream digest. Its issue says that
`--allow-no-digest` accepts it. See
[verify](../commands/verify.md#the-verdicts).

The issue of a record that strata could not check gives the error and the
output of strata. The error can quote the body of an answer. The issue shows
each tag of HTML and each mark of markdown in it as text, as
[the markdown comment](../reference/formats.md#the-markdown-comment) does. A
`@name` in it notifies nobody, and a `#12` in it links to no issue. A bare
address in it keeps its link. The output is in a fenced block that no line of
the output ends.

When `verify` checks nothing, for example when no pattern matches a file, the
script exits `2` and touches no issue. The script also exits `2` when `verify`
prints nothing, with each `jq` from 1.6. A host call that fails ends the script
with the status of that call.

A record finds a macro that changed only when it holds the digests of the
macro values. Take it with `strata snapshot <ref> --macros`, for a version, a
cluster, or a cluster group. A record without them reports `OK` after the macro
changes. See
[A macro value changes](../use-cases/macros.md).

A changed cluster value is not drift. `verify` exits `0` for it, so this job
opens no issue for it. See
[Clusters give variables different values](../use-cases/cluster-values.md).

An invalid pack is not drift either. `verify` exits `0` for it, so this job
opens no issue for it. See
[A registry deletes the tag of a pack](../use-cases/invalid-pack.md).

## Options

| Option | Default | Function |
| --- | --- | --- |
| `--repo OWNER/REPO` | `GITHUB_REPOSITORY`, or from `gh` | The repository, or the GitLab project. |
| `--host github\|gitlab` | from the CI variables | The code host. |
| `--label NAME` | `strata-drift` | The label of the issues. |
| `--allow-no-digest` | | Accept a pack with no upstream digest, as `verify --allow-no-digest` does. |
| `--who` | | Add who changed a record that drifted, and when, to its issue, as `verify --who` does. |
| `--dry-run` | | Print, and change nothing. |

A run finds its issues by the label. So an empty `--label`, or one of only
spaces, stops the script with exit `2` before any call. The message names
`--label`.
An option with no value after it also stops the script with exit `2`, and the
message names the option.

The script is in this repository, at `scripts/ci/verify-report.sh`. It needs
`strata`, `jq`, the Palette API key, and the tool of the host: a `gh` with a
login, or `curl` and a `GITLAB_TOKEN`. See [GitLab CI](./gitlab.md).

> **Schedule the runs minutes apart.** GitHub lists a new or closed issue about
> five seconds later. Two runs close together can open a second issue for one
> record.

## GitHub Actions

`examples/ci/github/strata.yml` is this job and the other four in one file,
ready to copy into `.github/workflows/`.

Call the reusable workflow from a scheduled workflow. The caller sets the
schedule and needs `issues: write`:

```yaml
on:
  schedule:
    - cron: "17 3 * * *"
  workflow_dispatch:
permissions:
  contents: read
  issues: write
jobs:
  strata:
    uses: como-technologies/strata/.github/workflows/verify.yml@v0.43.0
    with:
      records: releases/**/*.json
      strata-version: v0.43.0
    secrets:
      palette-api-key: ${{ secrets.PALETTE_API_KEY }}
```

| Input | Required | Function |
| --- | --- | --- |
| `records` | yes | Files or patterns, separated by spaces or new lines. Strata expands the patterns. An empty value stops the job: see [The reusable workflows](../install.md#the-reusable-workflows). |
| `strata-version` | yes | The strata release, a tag of this repository. An empty value, or `latest`, stops the job: see [The reusable workflows](../install.md#the-reusable-workflows). |
| `label` | no | The label of the issues. Default `strata-drift`. An empty value stops the job: see [The reusable workflows](../install.md#the-reusable-workflows). |
| `allow-no-digest` | no | Accept a pack with no upstream digest, for a registry that lists none. Default `false`. |
| `who` | no | Add who changed a record that drifted. Default `false`. |
| `version-labels` | no | Also run `strata same-release --labels`, and fail the job on a label with two contents. Its markdown report goes to the summary of the job. Default `false`. |
| `palette-api` | no | The address of a self-hosted Palette. |

The secret `palette-api-key` is required. Another scheduler runs the script
directly. On GitLab, the variables `STRATA_ALLOW_NO_DIGEST` and `STRATA_WHO` set
the two options: see [GitLab CI](./gitlab.md#the-variables).

`version-labels: true` runs a second step after the report, also when the
report failed. It needs a key that lists the projects of the tenant. On GitLab,
the variable `STRATA_VERSION_LABELS` runs the job `strata-version-labels`. See
[Find each label with two contents](../commands/same-release.md#find-each-label-with-two-contents).
