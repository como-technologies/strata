# More cases of `strata packs`

[`strata packs`](../../commands/packs.md) shows one example for each point. This page gives
the other cases, each with its output.

## The version that Palette marks

Palette marks one version of each pack in each registry as the latest. Palette
orders by semantic version, and strata does too: a pre-release or a rebuild such
as `1.21.1-rev1` is below `1.21.1`. So the highest version is the version that
Palette marks. Strata marks the same version, unless that version is a
pre-release:

```text
{{#include ../../output/packs-palette-latest.txt}}
```

The JSON gives `paletteLatest: true` on the version that Palette marks. Strata
omits the field on each other version:

```text
{{#include ../../output/packs-palette-latest-json.txt}}
```

See
[The version that Palette calls the latest](../../internals/palette/packs.md#the-version-that-palette-calls-the-latest).

## A pre-release that Palette marks

`--latest` keeps one line for each registry. It keeps a second line, with the
mark `latest in Palette`, only when Palette marks another version. This can
happen in two cases. The highest version is a pre-release, such as `1.22.0-rc.1`
above `1.21.1`: `@latest` skips it, and Palette marks the highest version. Or
Palette reads two versions as one, such as `1.30.0.1` and `1.30.0`, and marks
one of them: see
[The order of versions](../../internals/palette/profiles.md#the-order-of-versions).

Here is the first case:

```text
{{#include ../../output/packs-pre-release.txt}}
```

The JSON gives `latest` on the version that strata picks, and `paletteLatest` on
the version that Palette marks. They are two versions:

```text
{{#include ../../output/packs-pre-release-json.txt}}
```

`pack:<name>@latest` records `1.21.1`. Its note names the pre-release that it
skips:

```text
{{#include ../../output/packs-pre-release-record.txt}}
```

`strata behind` names the version of Palette on its bump line: see
[The pins that are behind](../../commands/behind.md#the-pins-that-are-behind).
`strata behind` does not name a pre-release as a newer version of a pin that is
not a pre-release: see [A pre-release](./behind.md#a-pre-release).

## The cloud of a version

A version supports a cloud by the rule of Palette for a pack in a profile: see
[A pack that supports a cloud](../../internals/palette/packs.md#a-pack-that-supports-a-cloud).
So `--cloud aws` keeps a version with the cloud type `all`, and a version with
no cloud type. `--cloud all` keeps each version. The JSON keeps each cloud type
that Palette gives, in name order.

## An empty answer

A cloud that no version supports is an answer, and an empty one: exit `0` and
one line, `no version of pack <name> supports <cloud>`. Without `--cloud`, a
pack with no version that Palette serves is an empty answer too:
`Palette serves no version of pack <name>`.
One example is a pack with no FIPS compliant version.

## An error

A registry the key cannot see is an error that lists the visible registries. A
pack that no registry has is `pack-name-not-found`. With `--registry`, a pack
that this registry does not have is `pack-not-found`. Each exits `2`.

### A registry that Palette does not sync

When one of the registries that strata asked is a registry that Palette does
not sync, the error names it. Palette lists a pack of such a registry only while
a profile pins the pack: see
[A pack that Palette makes at the create](../../internals/palette/packs.md#a-pack-that-palette-makes-at-the-create).

The error for `podinfo`, a chart of the registry `charts-auth`:

```text
{{#include ../../output/nodigest-chart-unsynced.txt}}
```

## The paged listing

Strata reads the paged pack listing for the versions, their digests and their
types, and each registry's own answer for the tags. The listing repeats a
version across pages, and `packs` counts it once. A pack with more than a
hundred versions lists completely: `kubernetes` in `Public Repo` had 133
versions, which [the live example checks](../../development/live-runs.md#packssh).

## A retired version

A version that Spectro Cloud retired has its state `deprecated`, `disabled`, or
`deleted` in the last column of the terminal. In markdown, the state is after
the version. When every version in a registry has the same state, the heading
says it too. The answer for the tags does not include the disabled and the
deleted versions. So when the listing shows such a version, strata asks again
with the `states` query, and each version gets its tags.

A version that Palette refuses in a profile, with the mark `disabled` of
Spectro Cloud, also says `disabled`. Palette serves its tags, so strata asks
nothing more for it. A profile cannot hold a disabled or a deleted version: see
[Pack states](../../internals/palette/packs.md#pack-states).

## A registry that answers 404 for the tags

A registry can answer 404 for the tags with and without the query. That answer
has no version. So strata lists only the disabled and the deleted versions of
the listing, with no tags. The heading says the state and `no tags`, or
`no tags: the registry answered 404` when the versions differ in state. The
other registries show as usual, and any other failure of that read stops the
command. The live example
[checks each state](../../development/live-runs.md#pack-statessh).

## A version with no digest

Some registries give no digest for a pack: a Helm registry with
synchronization off, and an OCI registry with the provider type `zarf`. A
version with no digest has `no digest` in the last column of the terminal, and
after the version in markdown.

When no version in the registry has a digest, the heading says `no digests` too:

```text
{{#include ../../output/nodigest-chart-packs.txt}}
```

Strata cannot see a change of the archive of such a version. `verify` reports
a record of it as `UNVERIFIED`, and `same-release` refuses it without
`--allow no-digest`. See [A pack has no digest](../../use-cases/no-digest.md). The
live example
[checks a pack of a Zarf registry](../../development/live-runs.md#registry-kindssh).

## A FIPS tenant

Palette applies the FIPS rule of the tenant to the answer of the registry, and
not to the listing. So in a FIPS tenant, the listing holds a version that
Palette refuses in a profile, and the registry gives that version no tag.
Strata omits each version that has no tag in the answer of the registry,
unless Spectro Cloud retired it as `disabled` or `deleted`.
`pack:<name>@latest` skips such a version too.

When no version of the pack is FIPS compliant, the registry answers 404, and
strata shows no version of that registry. The count of versions in the heading does not
include a version that strata omits. See
[The FIPS rule](../../internals/palette/packs.md#the-fips-rule).
