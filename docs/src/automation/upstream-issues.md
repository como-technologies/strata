# Upstream issues

`scripts/ci/upstream-report.sh` runs `strata behind` on a schedule. It keeps one
issue open for each pack that a record pins behind a newer version of its
registry, and closes the issue when each pin of the pack is current.

It is the other half of [Drift issues](./drift-issues.md), and it is a separate
job on purpose. Drift says that a version changed under its record: it is an
error.
Behind says that the registry has a newer version: it is a decision. One job
that reports both fails for two reasons, and each reason needs another person.

## What the script does

```text
{{#include ../output/behind-report.txt:1:14}}
```

Each issue has the marker `<!-- strata-behind: <pack> <registry uid> -->` on its
first line, and the label `strata-behind`:

- **Opened** on the first run that finds the pack behind. The issue says that
  this run is the first to find it behind.
- **Updated** on each later run. The issue gives the pinned versions, and the
  newer versions with the time Palette first listed each. It gives the impact of
  the bump, the versions that arrived since the last update, and each record
  that pins the pack.
- **Closed**, with a comment, on the first run where each pin of the pack is
  current.

For a pin that is behind a newer minor version, the newer column ends with
`; next patch <version>`. A pin with no newer patch of its own minor version
does not have this text. The patch is the newest patch of the minor version of
the pin. A team can take it before the move to the newest version. The script
reads it from `nextPatch` of `strata behind`: see
[The pins that are behind](../commands/behind.md#the-pins-that-are-behind).

A pack that strata could not check keeps its issue as it is. An issue of a pack
that no record pins is left alone.

The script opens no issue for a newer version of a profile, and its exit reads
the pins alone. `strata behind` names the newer profile versions: see
[Newer versions of a profile](../commands/behind.md#newer-versions-of-a-profile).

A pre-release is not a newer version of a pin that is final: see
[A pre-release](../reference/cases/behind.md#a-pre-release). So a pipeline that
publishes a pre-release for each build opens no issue for it. The issue opens
when the final version arrives.

The bump column of an issue gives the impact of the move to the newest version,
as the table above shows. It also says if Palette accepts the move, with the
lines that `strata behind` shows under the bump:

- `palette accepts`.
- `palette refuses`, with the code and the clusters. Each error has one line.
- `palette gave no answer`, with the reason.
- For a pin of the `k8s` layer, the line of strata that says that the move skips
  a minor version, with the next step.

See
[Palette accepts the move, or refuses it](../commands/behind.md#palette-accepts-the-move-or-refuses-it)
and [A move that skips a minor version](../reference/cases/behind.md#a-move-that-skips-a-minor-version).

The issue shows each text of an answer as text, as
[the markdown comment](../reference/formats.md#the-markdown-comment) does. Such
a text is a message of Palette, the error of a pin, the name of a registry, or
the subject of a record. A tag of HTML or a mark of markdown in it shows as
text. A `@name` in it notifies nobody, and a `#12` in it links to no issue. A
bare address in it keeps its link.

The name of the pack, each pinned version, a floating tag, and the path of a
record are in code spans. The fence of each span is longer than each run of
backticks in its value. The marker writes each `&`, `<`, and `>` of the pack
name as an entity, so a `-->` cannot end the comment.

## Two runs name what arrived

The second line of each issue keeps the pins of its pack as JSON, in a comment
that the host does not show. The next run gives them to `strata behind --since`,
so the issue names each version that arrived since its last update, with no
storage outside the code host. The JSON writes each `<`, `>`, and `&` as an
escape of JSON, such as `\u003c`. So a text of an answer cannot end the comment.
`--save FILE` keeps the report of the whole run, for a job that stores it.

## Run it

```bash
scripts/ci/upstream-report.sh 'releases/**/*.json'
```

| Option | What it does |
| --- | --- |
| `--repo OWNER/REPO` | The repository of the issues. The CI variables give it on a runner. |
| `--host github\|gitlab` | The code host. The CI variables choose it when this is absent. |
| `--label NAME` | The label of the issues. `strata-behind` by default. |
| `--no-impact` | Do not compare each pin that is behind with the newest version, and do not ask Palette about the move. |
| `--save FILE` | Keep the report of the run as JSON in `FILE`. |
| `--dry-run` | Print each issue body and the action for each issue, and call no host. |

A run finds its issues by the label. So an empty `--label`, or one of only
spaces, stops the script with exit `2` before any call. The message names
`--label`.
An option with no value after it also stops the script with exit `2`, and the
message names the option.

| Exit | Meaning |
| --- | --- |
| `0` | No pin is behind. |
| `1` | A pin is behind. |
| `2` | A pin could not be checked, or strata checked nothing. |

The script handles the issues first, so a scheduled job shows the state too.
When strata checked nothing, the script exits `2` and touches no issue. The
script also exits `2` when strata prints nothing, with each `jq` from 1.6.

## On a host

The GitHub drop-in `examples/ci/github/strata.yml` runs the job `upstream` on
the schedule of the drift report, through the reusable workflow
`.github/workflows/upstream.yml`. The GitLab drop-in
`examples/ci/gitlab/strata.yml` runs the job `strata-upstream` on a scheduled
pipeline. When `STRATA_SAVE` names a file, it runs `strata-upstream-save` in its place.
The host functions are the ones of `verify-report.sh`: see
[GitLab CI](./gitlab.md) for the token that the issues need.

| Option | GitHub input | GitLab variable |
| --- | --- | --- |
| `--label NAME` | `label` | `STRATA_BEHIND_LABEL` |
| `--no-impact` | `no-impact` | `STRATA_NO_IMPACT`, `true` or `false` |
| `--save FILE` | `save` | `STRATA_SAVE` |

The other inputs of the workflow are `records`, `strata-version`, and
`palette-api`. An empty `records`, `label`, or `strata-version` stops the job,
and so does a `strata-version` of `latest`: see
[The reusable workflows](../install.md#the-reusable-workflows). With `save`, the
workflow uploads the file as the artifact `strata-behind`, also when a pin is
behind and the job fails.
[GitLab CI](./gitlab.md#the-variables) says what the job does with `STRATA_SAVE`.
