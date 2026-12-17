# More cases of `strata same-release`

[`strata same-release`](../../commands/same-release.md) shows one example for each point. This page gives
the other cases, each with its output.

## A pair that fails

[A pair that fails](../../commands/same-release.md#a-pair-that-fails) shows a
reason. Each reason names the pack. For an `AUTHORED` change, the reason also
names the first changed value, or the first changed manifest. It uses the words
of `compare`, for example `manifest extra-rules changed` or `values changed (not
parseable as YAML on one side)`. See
[Promote a release to another project](../../use-cases/promote.md).

## Two projects in one run

The line `project` names the project of each record, by uid, when the two
differ. Strata reads a uid, a name, or a cluster in the configured project, or
in the project of a flag. To compare two projects, give each ref its project,
give a project for each side, or give two files.

A ref can also name its project, `project:<project>/<ref>`, and the project is a uid or a name:

```text
{{#include ../../output/projects-ref-same.txt}}
```

Each ref names its own project, so a chain of three projects needs no record
file. The project of a ref has priority over each flag.

A project can hold a copy of a version of the tenant, with its name and its
version. Then the name in that project names two versions, and strata refuses
it. Give the uid of the copy, as in `project:prod/<uid>`: see
[One version label holds two contents](../../use-cases/two-contents.md).

## Find each label with two contents

A label `<name>@<version>` can name two or more versions. A project can hold a
copy of a version of the tenant, or two projects can each hold a version of
one label. `--labels` finds each such label: see
[Find each label with two contents](../../commands/same-release.md#find-each-label-with-two-contents).
With a label of two contents, the command exits `1`.

`--project-name <name>` keeps the search to that project. Give it more than one
time for more projects. `--allow` accepts a difference, as it does for two
refs.

Palette lists each version with its scope, and it compares no two versions. So
strata reads the project listing of the tenant first. It reads the profile
versions of each project, with their scope, as `strata list profiles` does.
Then it records each version of a label with two or more versions, as
`snapshot` does, in the first project that lists it. The key must list the
projects of the tenant.

When strata cannot read a project or a version, the output names it with its
error, and the command exits `2`. The other labels stay in the output. A job
can run the command each night: see
[Check each night](../../loop.md#4-check-each-night).

## Pairs that pass

[Which pairs pass](../../commands/same-release.md#which-pairs-pass) gives each
result.

Another tag name of one build and a pack uid that Palette mints give `SAME CONTENT`, and `--allow registry-move` passes a registry move:

```text
{{#include ../../output/tag-same.txt}}
{{#include ../../output/manifest-same.txt}}
{{#include ../../output/move-allow.txt}}
```

A registry move can change the pack type, because the type follows the
registry: `spectro`, `helm`, or `oci`. A `manifest` pack comes from no
registry, so it never moves. Without `--allow registry-move`, the reason names
the move, so you can decide to allow it. See
[A pack comes from another registry](../../use-cases/registry-move.md).

A move from a registry that gives a digest to one that gives none is a loss of
what the root can show. A pair that differs for another reason stays
`DIFFERENT`, and its reasons name each pack with no digest too. See
[The content digest](../../internals/hashes.md#the-content-digest).

## A release under new version numbers

A pipeline can publish a candidate, test it, and then publish the same content
under its final numbers. Each team names the candidate in its own way, such as
`-g<sha12>`, `-rc.1`, `-mr<iid>.<pipeline>`, or `+build.5`. Strata reads no
suffix. It asks one question: do the two releases hold the same content, when
only the version numbers differ?
[A release under new version numbers](../../commands/same-release.md#a-release-under-new-version-numbers)
shows a pair that fails without an option, and passes with `--allow renumber`.

Strata pairs the packs of the two records by name and layer. Two
packs are a renumber when their versions differ, and their type, registry,
values, manifests, params, image list, and `imageId` are the same. The tag, the
pack uid, and the digest of the archive follow the version. The two profile
versions can differ too.

Any other difference gives the result of [Which pairs pass](../../commands/same-release.md#which-pairs-pass), and the reason names it:

```text
{{#include ../../output/renumber-edited.txt}}
```

The verdict lists each renumber as `<name>  <old> -> <new>`. It says
`pre-release to final` when the move is from a pre-release to its final version
in Semantic Versioning. That is a fact and not a condition, so a scheme of
names that is not Semantic Versioning passes too, such as `1.2.0-build5` to
`2026.11.0`.

`pairs[].renumbers` in the JSON gives each renumber:

```text
{{#include ../../output/renumber-json.txt}}
```

## The archives of the two builds

[The archives of the two builds](../../commands/same-release.md#the-archives-of-the-two-builds)
gives the fact of each renumber.

The `pack.json` of a new build holds the new version, so the build has a new
digest. The digest alone cannot show that only `pack.json` changed. So strata
reads the archive of each such pack from Palette, and compares the files of
the two archives. It does not compare `version` in `pack.json`.

Strata compares `pack.json` as JSON, so the white space and the order of the
keys do not count. A number of the file keeps each digit, by the rule of
[Numbers](../../internals/hashes.md#numbers). So `pack.json` differs when two
numbers differ after the 17th significant digit.

A chart of a Helm registry has no `pack.json`, and its `Chart.yaml` names the
version. So strata does not compare the line `version` of `Chart.yaml`. It
compares each other line of the file, also `appVersion`, the version of the
app, and the version of a dependency.

A new build of a pack can change a file that the profile does not show, such
as a default value of the pack. The values of the profile then stay the same.

Only the archive shows the change:

```text
{{#include ../../output/renumber-archive.txt}}
```

The JSON gives `pairs[].archivesCompared` and `pairs[].archivesChanged`:

```text
{{#include ../../output/renumber-archive-json.txt}}
```

### A download that holds no archive

The download can hold a file that is no archive in place of a chart of a Helm
registry. When the host of the chart refuses the file, Palette puts the error
answer of the host there. The route answers HTTP 200: see
[The download of a version](../../internals/palette/profiles.md#the-download-of-a-version).
Strata cannot show that the two builds of such a pack hold the same files.

So the renumber does not pass, and a reason names the version and what the file holds:

```text
{{#include ../../output/renumber-not-readable.txt}}
```

The reason gives the size of the file, and the start of its text on one line
when the file is text. Else it gives the error of the read.

`pairs[].archivesNotReadable` names each side whose file is no archive:

```text
{{#include ../../output/renumber-not-readable-json.txt}}
```

The markdown form shows each tag of the answer as text in a job summary or a pull request comment: see [The markdown comment](../formats.md#the-markdown-comment).

```text
{{#include ../../output/renumber-not-readable-markdown.txt}}
```

The list of the download can name the file of a pack that the download does not
hold. That pack gets the fact `archive: not readable`, and its reason is
`the download does not hold <path>`.

Strata reads the other packs of the download as before. A pack whose version
stays has no compare, so such a file does not change its pair. Get the chart
from another registry, or check its archive in your pipeline.

### Where strata reads the archives

Strata reads the archives from the download of each profile version: see
[The download of a version](../../internals/palette/profiles.md#the-download-of-a-version).
So `same-release --allow renumber` connects to Palette, also for two record
files. It reads each version in the project of its record, and reads it once.
It reads nothing when each renumber keeps its digest.

Palette takes one download of a version in 10 seconds. When another client
read the version less than 10 seconds before, Palette refuses with HTTP 429 and
the code `TooManyRequests`. Strata then waits 10 seconds before the next
download of the version, for each retry of `STRATA_RETRIES`. After the last
retry, it stops with the error `api`. Run the command again after 10 seconds.

### An archive that strata does not compare

**Check such an archive in your pipeline.** A line says
`archive: not compared` when strata cannot read the two archives. Palette
serves no archive of a pack of a private registry. It serves none of a pack of
an OCI registry of Helm charts or of Zarf packages. A record of a candidate, a
draft, or a cluster is no published version, so strata reads no download for
it. A manifest pack has no archive. Its content is its manifests, and the
records hold them.

`compare` reads no archive. It gives such a pack the impact `none` when its
version keeps its numbers: see [A renumber](../impact.md#a-renumber).
See [A release gets new version numbers](../../use-cases/renumber.md).

## A pack names another machine image

The root does not cover the annotations of a pack. So two records can have one
root, and their OS pack can name two machine images in `imageId`. Strata
compares the `imageId` of each pack that the two records hold. When the two
images differ, the pair is `DIFFERENT` under each policy, also when the roots
are equal.

The reason names the pack and the two images:

```text
{{#include ../../output/os-image-same-release.txt}}
```

Strata does not compare a side with no `imageId`. A record written before
strata kept the annotations has none. See
[The OS pack names a new machine image](../../use-cases/os-image.md).

## A macro has another value in each project

The values and the manifests of a version can read a macro, as
`{{.spectro.macro.<name>}}`. Each project gives the macro its own value. The
root covers the name of the macro and not its value. So one release can run
with a different configuration in each project.

Record each side with `snapshot --macros`. Then each record holds the digests
of its macro values, and strata compares them.

A macro with another value on each side gets a line under its pair:

```text
{{#include ../../output/promote-macro-changed.txt}}
```

The line does not change the result, and the exit stays `0`. The release is the
text, and each project gives the value.

`pairs[].macrosChanged` in the JSON names each macro:

```text
{{#include ../../output/promote-macro-changed-json.txt}}
```

When a record holds no digests, strata cannot compare the values. The line
under the pair names each macro that the content uses.

`pairs[].macrosNotCompared` in the JSON gives the same names:

```text
{{#include ../../output/promote-macro-not-compared.txt}}
```

See
[A macro has another value in each project](../../use-cases/promote.md#a-macro-has-another-value-in-each-project).

## A masked value

A pack whose values, or the content of one of its manifests, hold `********` gets
a line under its pair. The line is
`pack <key> has a masked value at <path>: an equal root does not show an equal secret`.
It does not change the result, and `pairs[].masked` in the JSON gives the same
fact. See [A secret changes in a pack value](../../use-cases/masked-value.md).
