# The watch

`--watch cluster:UID` reads the cluster, its summary, and its events every
`--every` seconds, and judges each watch rule. The diagram shows where the watch ends.

```mermaid
flowchart LR
  read["read the cluster,<br/>its summary, and its events"] --> judge{"judge each<br/>watch rule"}
  judge -->|"after --every seconds"| read
  judge -->|"a counted failure"| fault["end, with the event<br/>that shows the fault"]
  judge -->|"Running, Error, a deleted<br/>cluster, or --limit"| done["end"]
```

## A deleted cluster

A deleted cluster gives exit `0` when no counted rule failed. It ends the watch
at the first reading, also when its state is not `Deleted`.

The last line of the report says that the cluster is gone:

```text
{{#include ../../output/preflight-watch-gone.txt}}
```

A failed rule or an error keeps its own words, also for a deleted cluster. A
cluster that is not gone gives `OK: each counted check passed` when a counted
rule ran. The watch rules of this output are probes, so no counted rule ran,
and the last line starts with `NOT COUNTED`.

[More cases](../../reference/cases/preflight.md#the-watch) gives the other ends,
the lines of `--verbose`, and the colors. To see a watch on a real build,
run `just live-watch --build --down` in the live example
([The preflight checks](../../development/live-example.md#the-preflight-checks)).
