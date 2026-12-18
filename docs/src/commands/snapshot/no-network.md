# A record with no network

A record can come from the saved answers of Palette, or from a candidate file
of a version that is not in Palette yet. Neither needs a key.
[More cases](../../reference/cases/snapshot.md#a-record-with-no-network) gives
what each saved file holds.

```mermaid
flowchart LR
  palette["Palette"]
  online["record"]
  dir["the directory<br/>the saved answers, with the masks"]
  offline["the same record"]
  candidate["a candidate file<br/>or a profile export"]
  before["the record of a version<br/>before its publish"]
  palette -- "snapshot --raw-dir" --> online
  palette -- "snapshot --raw-dir" --> dir
  dir -- "snapshot --from-raw<br/>no network, no key" --> offline
  candidate -- "snapshot --from-candidate" --> before
```

## The saved answers of Palette

`--raw-dir` saves the API responses and the time of the read. `--from-raw`
builds the same snapshot from them later, with no network and no key. The two
options exclude each other.

| Part | What `--from-raw` does with it |
| --- | --- |
| A ref after `--from-raw` | The ref is optional, and fills `source.ref`. For a directory of a cluster, a ref of the form `cluster:<uid>/<profile>` also selects that one profile. Strata checks the ref against nothing else in the directory. |
| The time of the read | The record keeps the time of the read, not the time of the rebuild, so `verify` reports the version as unchanged since Palette answered. |
| `scope.json` | It keeps the project. A directory with no `scope.json` builds a snapshot at tenant scope. |
| The masks | Strata writes them before the save: see [The saved answers of Palette](../../reference/cases/snapshot.md#the-saved-answers-of-palette). |

The record from the directory has the root of the record from Palette:

```text
{{#include ../../output/snapshot-raw.txt}}
```

## A version before you publish it

`--from-candidate` builds a snapshot from a candidate file, or from a profile
export of Palette. See [strata candidate](../candidate.md),
[A profile export of Palette](../../reference/candidate-file.md#a-profile-export-of-palette), and
[Review a change before you publish it](../../use-cases/review.md).
