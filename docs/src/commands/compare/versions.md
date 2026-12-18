# Two versions

Compare two profile versions, two records of them, or two pack versions: what
changed, and the impact on the clusters that run it.
[The terminal report](../../reference/formats.md#the-terminal-report) gives
each line, and [Change flags and impact](../../reference/impact.md) each flag
and level.

## Compare two versions

A value of the CSI pack changed, and the impact `cluster-wide` says that each node gets the change:

```text
{{#include ../../output/compare-values.txt}}
```

## See the full diff

`--full` adds a unified diff of the raw values and of each changed manifest:

```text
{{#include ../../output/compare-full.txt}}
```

| Case | What to expect |
| --- | --- |
| A long value | The report cuts it, except with `--full`. The JSON document always holds it whole. [Report formats](../../reference/formats.md#the-terminal-report) gives the length. |
| `--no-comments` | It omits each line that is only a comment or only blanks. |
| `--json` | `--full` puts the text in the field `unified`: see [The field unified](../../reference/documents.md#the-field-unified). |
| A value that came with the new version of its pack | `--full` marks it with `(from the new version)`. See [The values that came with the new version](../../reference/impact.md#the-values-that-came-with-the-new-version). |

## The images and the charts of a pack

When the image list or the chart list of a pack changes, the pack shows `IMAGES` or `CHARTS`, and a line names each one:

```text
{{#include ../../output/pack-compare-images.txt}}
```

## A version that replaces nodes

On the OS or Kubernetes layer, `IDENTITY` with a new version means a new pack build, and Palette replaces the nodes of a kubeadm cluster:

```text
{{#include ../../output/compare-repave.txt:1:25}}
...
```

| Case | What to do |
| --- | --- |
| `repave` | Schedule a maintenance window. The level is a hint from a table of one upgrade engine: ask Palette with [`--repave`](repave.md). |
| The same pack uid under another tag name | Nothing: it replaces no node. See [One pack build under two tag names](../../use-cases/tag-name.md). |

## The checks of a move

| Check | Why |
| --- | --- |
| Two versions of one profile | `compare` reads side B as the next version of side A. It makes two checks of the move, as [`behind`](../behind.md#the-move-to-the-newest-profile-version) does. The checks send no request, and they do not change the exit. |
| A required variable with no default value that side B adds | Palette refuses an update that gives such a variable no value, with `InvalidVariable`. |
| A move of Kubernetes that skips a minor version | The line names the rule and the next minor version. `compare` reads no registry: see [What the route does not check](./validate.md#what-the-route-does-not-check). |

Here `aws-stack@1.1.1` adds the required variable `platform_owner`, which has no default value:

```text
{{#include ../../output/compare-profile-checks-lines.txt}}
```

## A version that only changes its numbers

A pre-release that a pipeline builds again under its final number, with the same content, gets the impact `none (renumber only)`:

```text
{{#include ../../output/renumber-compare-json.txt}}
```

`compare` does not read the archives of the two builds, and
`same-release --allow renumber` reads them. See
[A renumber](../../reference/impact.md#a-renumber).
[More cases](../../reference/cases/compare.md#two-versions) gives the other
cases of two versions.
