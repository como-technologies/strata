# Confidence and promotion

`--promotion` compares the level of each rule with the runs of the ledger:
which probes meet the bar, and which preflight checks no longer do. Exit `1`
when a level disagrees with the ledger. See
[Confidence](../../internals/preflight.md#confidence).

## The runs of the ledger

`--ledger FILE` adds the runs of a company to the runs of the lab, and here no level disagrees with the lab:

```text
{{#include ../../output/preflight-promotion.txt}}
```

## The runs of one release

`--release RELEASE` makes `--promotion` count only the runs of that release, and here the runs of the lab are older runs:

```text
{{#include ../../output/preflight-promotion-release.txt}}
```

The runs of the lab in the ledger of the binary have no release. A run with no
release is a run of an older release. A run of a later release counts for
nothing, and it is not an older run.
[More cases](../../reference/cases/preflight.md#confidence-and-promotion) gives
the case of an upgrade of Palette.
