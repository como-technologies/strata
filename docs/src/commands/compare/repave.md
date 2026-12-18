# Ask Palette if the change repaves

The `repave` level comes from a table that Palette does not use, and for a
cluster, Palette answers the question itself. `--repave` sends Palette the
change from what the cluster runs to a profile version, and prints the answer
beside the level. One side must be a cluster, and the other a profile version
that Palette holds, in either order.

## How strata asks

```mermaid
flowchart LR
  C["The cluster side:<br/>what the cluster runs"] --> S["strata compare --repave"]
  V["The other side: a profile version,<br/>or the update that waits"] --> S
  S -- "the change: each profile by uid,<br/>with the pack values of the move" --> P["POST validate/repave<br/>of the cluster, or of its template"]
  P -- "repave or no repave,<br/>with a reason for each pack" --> R["The palette line,<br/>beside the level of the table"]
```

| Part | What to know |
| --- | --- |
| The `palette` line | The answer of the check: the code, the pack, and the config keys that differ. See [The look of each line](../../reference/formats.md#the-look-of-each-line) and [The codes of a reason](../../internals/palette/validate-routes.md#the-codes-of-a-reason). |
| The values | Strata does not compare the values: Palette does. A change of a key that is not on the list of Palette repaves nothing. |
| The profiles | The report compares the version with the profile of the cluster that the version replaces: see [What a cluster side holds](clusters.md#what-a-cluster-side-holds). The request names each profile that the cluster runs: see [The body of a move](../../reference/cases/compare.md#the-body-of-a-move). |
| The cost | `--repave` costs two requests, the cluster document and one `POST` to `/v1/spectroclusters/<uid>/validate/repave`. The `POST` asks a question, and the cluster keeps its instances. For a cluster or a change with the pack `virtual-machine-orchestrator`, `spectro-vm-dashboard`, or `vm-migration-assistant`, Palette can also save the address of the console of that pack. See [What the route saves](../../internals/palette/validate-routes.md#what-the-route-saves). |
| A pull request | The comment of a pull request asks the same question: see [Ask Palette if the change repaves](../../automation/pr-comments.md#ask-palette-if-the-change-repaves). |

## Ask about a move

Here the version adds a kubeadm command, and the key `kubeadmconfig.postKubeadmCommands` is on the list of Palette:

```text
{{#include ../../output/repave-kubeadm-lines.txt}}
```

## When the table and Palette disagree

Here the Kubernetes pack moves to another version, and Palette answers as it does for an Edge cluster, where that change repaves nothing:

```text
{{#include ../../output/repave-disagree-lines.txt}}
```

| The level of the table | The answer of Palette | `agrees`, and the report |
| --- | --- | --- |
| `repave` | No repave | `false`, and a `note`. The note is the signal that the table is wrong for the environment, or for the change. |
| `cluster-wide`, `in-place`, `sync`, or `none` | Repave | `false`, and a `note` that names the two answers: see [A key from a variable](../../reference/cases/compare.md#a-key-from-a-variable). |
| `may-repave` | Either answer | `true`: the level says that a repave is possible. |

## Ask about the update that waits

With `cluster:<cluster>@pending` as the other side, Palette says whether the cluster repaves when it takes the update:

```text
{{#include ../../output/edited-repave-lines.txt}}
```

| Case | What strata does |
| --- | --- |
| The request | The update is an edit in place, so each profile keeps its uid: see [The body of an update that waits](../../reference/cases/compare.md#the-body-of-an-update-that-waits). |
| A record of the update that holds a profile that the cluster does not run now | The error `stale-record`, before the `POST`. Record the update again: see [More cases](../../reference/cases/compare.md#a-record-of-the-update-that-is-older-than-the-cluster). |

## A cluster in a cluster template

When a cluster template governs the cluster, `--repave` asks the route of the template, and a first `palette` line names the template:

```text
{{#include ../../output/repave-template-lines.txt}}
```

| Case | What strata does |
| --- | --- |
| The route of the cluster | Strata does not send it. Palette compares nothing there for such a cluster, and the answer looks like "no repave". See [The lock of a cluster template](../../internals/palette/profiles.md#the-lock-of-a-cluster-template). |
| The route of the template | `POST /v1/spectroclusters/clusterTemplates/<uid>/validate/repave`, with the profiles by uid, no pack values, and `isUpgradeNow: false`. The cluster document names the template in `spec.clusterTemplate.uid`. |
| A version that the cluster runs now, or an update that waits and changes a profile | The error `cluster-template-governs`, before the `POST`: see [More cases](../../reference/cases/compare.md#a-version-that-a-cluster-in-a-template-runs). |

## Usage errors

Two profile versions are a usage error, and so are two clusters other than a cluster and the update that waits for it:

```text
{{#include ../../output/repave-usage.txt}}
{{#include ../../output/edited-repave-usage.txt}}
```

Palette answers for one cluster, and not for an edge host or a cluster group,
so these are a usage error too. Strata reads the refs alone and refuses the pair before any
request, so the run needs no key. A record file shows its side when strata
reads the file, and that read is no request.
[More cases](../../reference/cases/compare.md#ask-palette-if-the-change-repaves)
gives two records with no cluster, the JSON of the answer, and the other cases
of `--repave`.
