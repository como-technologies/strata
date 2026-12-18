# More cases of `strata candidate`

[`strata candidate`](../../commands/candidate.md) shows one example for each point. This page gives
the other cases, each with its output.

## The snapshot of a candidate

The root of a candidate from a published version equals the root of that
version: see
[Build the snapshot of a candidate](../../commands/candidate.md#build-the-snapshot-of-a-candidate).
The two roots stay equal when the registry still has the same pack versions.

After a person edits the published version in place, `same-release` between
the candidate and the version fails and names the edited value.

## Ask Palette before you publish

[Ask Palette before you publish](../../commands/candidate.md#ask-palette-before-you-publish)
shows a refusal and an accept. Strata sends the candidate to the import validate
route in the shape of a profile export, with the registry of each pack from
`GET /v1/registries/metadata`. No route checks the layers of the type, the core
layers, the cloud of each pack, or the tag of a pack that Palette makes. Strata
checks them before any request: see
[The gaps that strata fills](../../internals/palette/profiles.md#the-gaps-that-strata-fills).

When Palette refuses, strata prints one line for each error, exits `2`, and
writes no record. With `--json`, the error holds each error in `errors`, and
strata prints no such line: see [Errors](../errors.md).

### A version that the project holds

The candidate here comes from the published 1.1.1, and the project holds that version:

```text
{{#include ../../output/candidate-validate-exists.txt}}
```

### A version that Palette does not parse

A version that Palette does not parse gets a refusal from the name route and from the import validate route, and strata prints it once:

```text
{{#include ../../output/candidate-validate-version.txt}}
```

### A pack that Spectro Cloud disabled

Spectro Cloud marks some versions as `disabled`. A profile must not hold such a
version. Palette serves it, so strata records it without `--validate`.

With `--validate`, the import validate route refuses the candidate, and the message names the pack:

```text
{{#include ../../output/candidate-validate-disabled.txt}}
```

### A refusal of the whole request

A refusal of the whole request, for example values that are not YAML, names no
pack. The API schema refuses two equal layers with HTTP 422, and the code is
the number `610`.

### The accept with `--json`

The line `palette    accepts` says what Palette accepts.
[The look of each line](../formats.md#the-look-of-each-line) gives the stream
and the place of the line. `--json` changes only the error, so an accept writes
the same line.

With `--json --quiet` and `-o`, it is the one line of output:

```text
{{#include ../../output/candidate-validate-accepts-json.txt}}
```

### A version that Palette holds

`strata snapshot <name>@<version> --validate` asks the same of a version that
Palette holds, as an update of itself, with
`POST /v1/clusterprofiles/{uid}/validate/packs`.

Palette then also checks the packs against the clusters that run the version:

```text
{{#include ../../output/snapshot-validate-version.txt}}
```

Without `-o`, the record goes to standard output. On a terminal, the record
does not hide the answer: see
[The look of each line](../formats.md#the-look-of-each-line).

Here the answer comes after the end of the record:

```text
{{#include ../../output/snapshot-validate-stdout-lines.txt}}
```

The `-q` option does not drop the sentence, because the answer is what
`--validate` asks for.

### `--validate` with `--from-raw`

`--validate` needs the network, so strata refuses it with `--from-raw`:

```text
{{#include ../../output/snapshot-validate-usage.txt}}
```
