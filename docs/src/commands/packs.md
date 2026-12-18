# strata packs

`strata packs <name>` lists the versions that the registries offer for one
pack, newest first, with the tags that point at each version.
[More cases of `strata packs`](../reference/cases/packs.md) gives the edge
cases, such as a retired version, a version with no digest, and a FIPS tenant.

The first versions of `csi-aws-ebs` in `Public Repo`:

```text
{{#include ../output/packs-list.txt:1:8}}
...
```

| Part | What it gives |
| --- | --- |
| The heading of a registry | `registry <registry>, pack <name>: <count>`. So each row below it gives one version, and a pack ref takes the two names: `pack:<registry>/<name>@<version>`. |
| The columns of a row | The version, the pack uid of that build, the pack type, the clouds it supports, and every tag that points at it. |
| The tags | The exact tag comes first, then the floating tags above it: `1.65.0`, then `1.65.x`, then `1.x`. |

## Which version is the newest

`--latest` keeps one line for each registry that has the pack:

```text
{{#include ../output/packs-latest.txt}}
```

| Rule | What it says |
| --- | --- |
| The newest version | That line is the version that `pack:<name>@latest` records: the highest version that is not a pre-release, of the versions that the listing keeps. This is the question a bump asks: the pin is current when it names that version. |
| A pre-release | A pre-release is below its version. A registry that has no version that is not a pre-release gives its highest pre-release. |
| The versions that the registry serves | The listing and the ref pick from one list: the versions that the registry serves. If `1.30.0` has no tag and `1.29.0` has one, the mark and the ref give `1.29.0`. See [The FIPS rule](../internals/palette/packs.md#the-fips-rule). |
| `--cloud` | The ref ignores `--cloud`, so that option can make the mark and the ref differ. With `--cloud`, the listing keeps the versions of that cloud. If `aws` has `2.0.0` and `gcp` has `1.0.0`, `--cloud gcp` marks `1.0.0`, and the ref records `2.0.0`. |
| The mark of Palette | Palette marks one version of each pack in each registry as the latest: see [The version that Palette marks](../reference/cases/packs.md#the-version-that-palette-marks). |

## One registry, or one cloud

`--registry` and `--cloud` keep one registry and one cloud, here with `--latest`:

```text
{{#include ../output/packs-cloud.txt}}
```

## For a script

`--json` writes [`strata-packs/1`](../reference/documents.md#strata-packs1), and `strata schema packs` prints its JSON Schema:

```text
{{#include ../output/packs-json.txt}}
```

## What to expect

| Exit | Meaning |
| --- | --- |
| `0` | The listing, which can be empty when `--cloud` keeps nothing: see [An empty answer](../reference/cases/packs.md#an-empty-answer). |
| `2` | Strata could not answer: no such registry, or no registry has the pack. See [An error](../reference/cases/packs.md#an-error). |

## Options

The help of the command:

```text
{{#include ../output/help-packs.txt}}
```

| Option | Function |
| --- | --- |
| `--registry NAME` | Only this registry, by its name or its uid. [`strata list registries`](./list.md#list-the-registries) names each one. |
| `--cloud TYPE` | Keep the versions that support this cloud, such as `aws`, by [the rule of Palette](../internals/palette/packs.md#a-pack-that-supports-a-cloud). `latest` marks the highest of them that is not a pre-release. |
| `--latest` | Only the version that `@latest` names in each registry, and the version that Palette calls the latest when it is a different one. |
| `--project <uid>`, `--project-name <name>` | Read the registries in that project, in place of the configured project. `--project ''` is tenant scope. |
| `--format`, `--json`, `--compact`, `--color`, `--no-color`, `-q` (`--quiet`) | The output options that each report command takes: see [Output formats](./index.md#output-formats). |
