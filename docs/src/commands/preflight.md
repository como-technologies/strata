# strata preflight

Check that Palette can build a cluster, before the build. The input is the body
of the create, `POST /v1/spectroclusters/{cloudType}`, or a cluster as Palette
holds it now. Strata runs each rule of a catalog against it and reports what
stops the build, with the command that shows the same thing by hand.

```mermaid
flowchart LR
  body["the body of a create,<br/>or cluster:UID"]
  static["static tier: no key"]
  palette["live tier: the<br/>validate routes of Palette"]
  cloud["live tier: the<br/>tool of the cloud"]
  report["the report:<br/>exit 0, 1, or 2"]
  body --> static --> report
  body --> palette --> report
  body --> cloud --> report
```

## Run it

`strata preflight` runs the `strata-preflight` binary beside it, and that
binary also runs on its own, with the same arguments.

The input is a file, or a cluster as Palette holds it:

```bash
strata preflight cluster.json --cloud eks      # the body of a create
strata preflight cluster:payments              # a cluster as Palette holds it
strata preflight cluster:payments change.json  # a change of its pools or profiles
strata preflight --watch cluster:payments      # during the build
```

Here the static tier checks the body of a create:

```text
{{#include ../output/preflight-static.txt}}
```

## What preflight reads and writes

| Page | What it holds | Options |
| --- | --- | --- |
| [The static tier and the live tier](preflight/tiers.md) | The checks without a key, and with the answers of Palette. | `--cloud`, `--records`, `--tier`, `--offline`, `--no-exec`, `-v` (`--verbose`) |
| [The report](preflight/report.md) | The report as JSON, and the files on disk. | `--out`, `--world`, `--schema` |
| [The rules and the custom probes](preflight/rules.md) | The catalog, and a file of your own probes. | `--rules`, `--rule`, `--probes` |
| [The watch](preflight/watch.md) | A cluster during its build. | `--watch`, `--every`, `--limit` |
| [Confidence and promotion](preflight/promotion.md) | The runs of the ledger against the level of each rule. | `--promotion`, `--ledger` |
| [More cases](../reference/cases/preflight.md) | The other cases. | |

## Exit codes, and `--strict`

| Exit | Meaning |
| --- | --- |
| `0` | No counted check failed. A failed probe is not counted. The last line is `OK` when each counted check passed, and `NOT COUNTED` when no counted check ran. |
| `1` | A counted check failed, or the readiness is under `--ready`. |
| `2` | Strata could not answer: no key for a live tier, Palette did not answer, or a program failed. |

| Option | What counts |
| --- | --- |
| `--strict` | A failed probe counts as a failed check. |
| `--ready 80` | The [readiness](../internals/preflight.md#readiness-and-the-80-gate): exit `1` under 80%. |

## Options

The help of the command:

```text
{{#include ../output/help-preflight.txt}}
```

| Option | What it does |
| --- | --- |
| `--release` | [The release of Palette](../internals/palette/limits.md#the-release-of-palette), and [The runs of one release](preflight/promotion.md#the-runs-of-one-release). |
| `--format`, `--json`, `--compact`, `--no-color`, `--color`, `-q` (`--quiet`) | [Output formats](./index.md#output-formats), with `html` as one more format. |
| `-V`, `--version` | Prints the version of `strata-preflight`, which a release keeps equal to the version of `strata`. |
