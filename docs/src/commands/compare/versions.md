# Two versions

Two profile versions, two records of them, or two pack versions: what changed,
and the impact on the clusters that run it. [strata compare](../compare.md)
gives the other questions, the notes, what to expect, and the options.

## Compare two versions

```text
{{#include ../../output/compare-values.txt}}
```

Read the report from the top:

1. The two sides, with their uids.
2. `root`: the two roots and the result. `IDENTICAL`, `SAME CONTENT`, or
   `CHANGED`.
3. `consumers`: how many clusters used each side when strata read it. Only a
   profile version has consumers. Against a cluster or a pack, the line gives
   the profile side alone, and it tells you if that cluster is one of the
   consumers. Between two clusters, or two packs, there is no line.
4. `variables`: the profile variables.
5. One line for each pack, in layer order. A changed pack shows its
   [change flags](../../reference/impact.md): `IDENTITY`, `UPSTREAM`, `AUTHORED`.
   Below it are the changed values and the impact on running clusters. A value
   that reads a profile variable on side B, and not on side A, ends with
   `(from a variable)`. The cluster gives the value of the variable, so the
   report cannot give it.

Here a value of the CSI pack changed. The impact is `cluster-wide`: each node
gets the change.

## See the full diff

`--full` adds a unified diff of the raw values and of each changed manifest:

```text
{{#include ../../output/compare-full.txt}}
```

The text report cuts a long value. With `--full`, the report shows each value
whole, and the JSON document always does.
[Report formats](../../reference/formats.md#the-terminal-report) gives the
length at which the report cuts.

Each text of the diff ends with a line break. So when one side ends with a line
break and the other does not, the diff does not show the last line as removed
and added again.

`--no-comments` with `--full` omits each line that is only a comment or only
blanks, on each side. The values of a pack often hold more lines of comments
than values. Here the values of `aws-stack@1.1.2` change one value of the pack
`csi-aws-ebs` that the registry gives. The diff of `--full` holds three lines of
comments:

```text
{{#include ../../output/pack-layer-full-diff.txt}}
```

With `--no-comments`, each line of the diff is a value:

```text
{{#include ../../output/pack-layer-no-comments-diff.txt}}
```

The option reads each line as text, also a line in a block of text such as a
script. The numbers in each `@@` line count the lines that the diff keeps.

With `--json`, `--full` puts the same text in the field `unified`. It is one
string. Without `--full`, the document has no `unified`. A pack with changed
values has `values.unified`. This filter cuts the string to its first four lines:

```text
{{#include ../../output/compare-full-json.txt}}
```

Each entry of `manifests[]` has `unified` too. This output shows a whole
string. The manifest is the one of
[One manifest in two profiles](../../use-cases/manifest-pack.md):

```text
{{#include ../../output/manifest-full-json.txt}}
```

An added manifest or a removed manifest has its text against an empty side.
[The field unified](../../reference/documents.md#the-field-unified) says what
else the text holds.

## The images and the charts of a pack

The values of a pack declare the images that it pulls, `pack.content.images`,
and an add-on pack the Helm charts, `pack.content.charts`. When one of those
lists changes, the pack shows `IMAGES` or `CHARTS` beside `AUTHORED`, a line
names each image or chart that moved, and an `images` line under `root` counts
them across the packs:

```text
{{#include ../../output/pack-compare-images.txt}}
```

Between two profile versions, `--json` counts them in `summary`, and flags each
pack:

```text
{{#include ../../output/compare-images-count.txt}}
```

Palette mirrors the images of a pack version under a path that holds the
version, such as `…/packs/csi-aws-ebs/1.65.0/aws-ebs-csi-driver`. Strata reads a
path segment that is the version of the pack as `<version>`, so one image keeps
one repository across versions, and a version bump shows each image as
retagged:
`~ image …/csi-aws-ebs/<version>/aws-ebs-csi-driver: v1.63.1 -> v1.65.0`.

The list holds the text that the pack names. An image pushed again under one
tag does not show: see
[A vendor rebuilds an image under one tag](../../use-cases/image-tag.md).

## A version that replaces nodes

```text
{{#include ../../output/compare-repave.txt:1:25}}
...
```

`IDENTITY` with a new version on the OS or Kubernetes layer means a new pack
build: on a kubeadm cluster, Palette replaces the nodes (`repave`). Schedule a
maintenance window for this release. The level is a hint from a table that
describes one upgrade engine: see
[Ask Palette if the change repaves](repave.md). `IDENTITY` with the same pack
uid and another tag name replaces no node: see
[One pack build under two tag names](../../use-cases/tag-name.md).

## A version that only changes its numbers

A pipeline can build a pre-release again under its final number, with the same
content. Then `compare` gives the pack the impact `none (renumber only)`, also
on the OS and the Kubernetes layers. The version must keep its numbers, and the
values, manifests, params, and images must stay. A number that a version omits
is `0`, so `1.2-rc.1` and `1.2.0` keep their numbers:

```text
{{#include ../../output/renumber-compare-json.txt}}
```

A move to other numbers keeps the level of its layer, also with the same values.
`compare` does not read the archives of the two builds.
`same-release --allow renumber` reads them. See
[A renumber](../../reference/impact.md#a-renumber).

## The checks of a move

When the two sides are two versions of one profile, `compare` reads side B as the next
version of side A. It makes two checks of the move from A to B, as `behind` does for the
move to the newest version: see [The move to the newest profile
version](../behind.md#the-move-to-the-newest-profile-version). Here `aws-stack@1.1.1`
adds the required variable `platform_owner`, which has no default value:

```text
{{#include ../../output/compare-profile-checks-lines.txt}}
```

- **A required variable with no default value** that side B adds. Palette refuses an
  update that gives such a variable no value, with `InvalidVariable`.
- **A move of Kubernetes that skips a minor version.** The line names the rule of
  Kubernetes and the next minor version. `compare` reads no registry, so it names no
  version of that minor version: see [What the route does not
  check](./validate.md#what-the-route-does-not-check).

`--json` gives the checks in `updateChecks`:

```text
{{#include ../../output/compare-profile-checks-json.txt}}
```

The checks send no request, and they do not change the exit. Two versions of one
profile have one name and two versions, and each side names its uid. So a published
version and its record count, and a candidate does not, because it has no uid yet. For
a cluster side, use `--validate`: it checks the move from the cluster to the profile
version, and asks Palette about the packs.
