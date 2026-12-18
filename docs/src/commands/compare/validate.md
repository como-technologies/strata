# Ask Palette if it accepts the packs

`--validate` asks Palette if it accepts the packs of a change on one cluster,
and prints the answer. A profile version can pass all checks on its own and
fail on a cluster. The sides follow the rules of [`--repave`](repave.md): one
side must be a cluster, and the other a profile version that Palette holds, in
either order.

## Which route strata asks

```mermaid
flowchart LR
  M["A cluster and<br/>a profile version"] --> Q{"Does the cluster<br/>run the version?"}
  Q -- "no" --> C["POST /v1/spectroclusters/{uid}/validate/packs"]
  Q -- "yes" --> V["POST /v1/clusterprofiles/{uid}/validate/packs"]
  C --> A["palette accepts, or<br/>palette refuses for each error"]
  V --> A
```

| Case | What to know |
| --- | --- |
| The cost | The cluster document and one `POST`, which changes nothing: see [The validate routes](../../internals/palette/validate-routes.md#post-v1spectroclustersuidvalidatepacks). |
| A version that the cluster runs | The route of the cluster checks no [sent tag](../../internals/palette/validate-routes.md#the-sent-tag). So strata asks the route of the version, and Palette checks the packs against each cluster that runs it. |

## Palette refuses the packs

Here the Kubernetes pack moves to 1.36.3, and that version needs a newer CNI pack than the cluster runs:

```text
{{#include ../../output/validate-refuses-lines.txt}}
```

| Line | What it says |
| --- | --- |
| `palette    refuses` | One error: the code, the pack after `for pack`, and the sentence of Palette. The answer comes last, and does not change the exit. |
| `palette    accepts` | No error for the packs of the move. It does not cover each rule of the update. |

## What the route does not check

| Rule of the update | What strata does |
| --- | --- |
| A required variable with no default value | It names each such variable that the version adds. The body of the route holds no value of a variable. |
| A move of Kubernetes that skips a minor version | It names the next minor version. A pack can also declare an upgrade window: the route then refuses the move, and the `note` stays. |
| Both | A `note` line before the answer of Palette. See [The checks of an update](../../internals/palette/profiles.md#the-checks-of-an-update). |

Here the cluster `search` runs Kubernetes 1.34.9, and `aws-stack@1.1.1` pins 1.36.2 with no upgrade window:

```text
{{#include ../../output/validate-skip-lines.txt}}
```

`compare` reads no registry, so it names no version of that minor version:
[`strata behind`](../../reference/cases/behind.md#a-move-that-skips-a-minor-version) names one.
The checks send no request, and they do not change the exit.
[More cases](../../reference/cases/compare.md#ask-palette-if-it-accepts-the-packs)
gives the other cases of `--validate`.
