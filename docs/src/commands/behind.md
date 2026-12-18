# strata behind

Report the pack versions that records pin, and the newer versions that the
registries offer. Also report the profile versions that records hold, and the
newer versions of each profile that Palette holds.
`verify` asks whether Palette still has what a record holds, and `behind` asks
whether the registry or the pipeline has a newer version since then.

## What behind reads

The examples use the project `dev`, whose records hold `aws-stack@1.0.0` and
`aws-stack@1.1.1`. [More cases of `strata behind`](../reference/cases/behind.md)
gives the edge cases.

```mermaid
flowchart LR
    records["Records"] --> pins["Pins of packs"]
    records --> held["Profile versions"]
    pins --> registry["The registry listing in Palette"]
    held --> versions["The versions of the profile in Palette"]
    registry --> rows["Rows: behind, current, or not checked"]
    versions --> rows
    rows --> bump["bump to: the comparison of the move"]
    bump --> answer["palette accepts, or palette refuses"]
```

## The pins that are behind

Each line is one pack version that the records pin from one registry:

```text
{{#include ../output/behind.txt}}
```

| Line | What it says |
| --- | --- |
| The first line | It counts each pin one time, by its state: `behind`, `current`, or `not checked`. So the counts add up to the pins. A pin whose comparison failed is `not checked`, also when it is behind. The count in parentheses is the pins with a floating tag, and each of them is also behind or current. The profile versions have counts of their own, in the same form, and they can also be `gone`. |
| A pin | The line names it by its pack ref, `pack:<registry>/<name>@<version>`, in single quotes when it holds a space. A copy of the ref pastes back into `strata compare` or `strata snapshot`. A pin that is behind names the newer versions, newest first: see [The rules of a newer version](../reference/cases/behind.md#the-rules-of-a-newer-version). |
| `bump to` | What a move to the newest version does: the impact level and the change flags of `compare pack:<name>@<pinned> pack:<name>@<newest>`. See [Change flags and impact](../reference/impact.md). |
| `; Palette calls <version> the latest` | Palette calls a different newer version the latest: see [Which version is the newest](./packs.md#which-version-is-the-newest). |
| `next patch` | The newest patch of the minor version of the pin: see [The next patch](../reference/cases/behind.md#the-next-patch). |
| `carries` | The newer profile version that pins a newer version of the pack: see [The newer profile version that carries a newer pack](#the-newer-profile-version-that-carries-a-newer-pack). |
| `pinned by` | Each record that pins it. For a cluster with many profiles, the line names the profile that holds the pack: see [A cluster with many profiles](#a-cluster-with-many-profiles). |
| `[profile]` | The last lines name the profile versions of the records: see [Newer versions of a profile](#newer-versions-of-a-profile). |

## Only the rows that are behind

`--behind-only` omits each pin and each profile version that is current, and
the first line still counts each one:

```text
{{#include ../output/behind-only.txt}}
```

| Row | What `--behind-only` does |
| --- | --- |
| The exit | It does not change. |
| A row that strata could not check | It stays, because the exit is `2` for it. A profile version that is `gone` stays too. |
| `--json` | It keeps each row: see [The JSON of `--behind-only`](../reference/cases/behind.md#the-json-of---behind-only). |

## A cluster with many profiles

Here the cluster `payments` runs `aws-stack@1.0.0` and three add-on profiles,
and `--behind-only` omits the rows that are current:

```text
{{#include ../output/behind-only-cluster.txt}}
```

| Part | What it says |
| --- | --- |
| The title | A record of a cluster holds each profile that the cluster runs. When it holds two or more, its title gives their count, such as `4 profiles on cluster payments`. So the title does not say which profile holds a pack. |
| `pinned by` | The line `pinned by` of a pin names the profile of the cluster that holds the pack: see [The owner of a pin](../reference/cases/behind.md#the-owner-of-a-pin). The line of a profile version names that version. |

## Newer versions of a profile

| Record | The profile versions that `behind` reads |
| --- | --- |
| A record of a profile version | That version. |
| A record of a cluster, an edge host, or a cluster group | Each profile that it runs. |
| A candidate, a pack record, and a record of an app profile | None. |

Here `dev` holds `aws-stack` 1.1.0 and the pre-release 1.2.0-rc.1 after the
record of 1.0.0, `prod` holds 1.3.0, and the tenant holds 2.0.0:

```text
{{#include ../output/behind-profile-lines.txt}}
```

| Line or rule | What it says |
| --- | --- |
| `[profile]` | Exit `1`: a profile version is behind, as a pin is. The line names the version that the records hold by its ref, `<name>@<version>`, and the scope of the version. Then it names the newer versions, newest first. |
| The line under it | The time that Palette created the newest version. Palette gives no time of the publish. |
| Palette selects the versions | Of the same name in the scope of the version. So `behind` does not name 1.3.0 of `prod` or 2.0.0 of the tenant. See [The versions of a profile](../internals/palette/profiles.md#the-versions-of-a-profile). |
| Strata orders the versions | As it orders the versions of a pin: see [A pre-release](../reference/cases/behind.md#a-pre-release). Palette gives the list in no order, and no route says that a version is newer. See [A newer version of a profile](../internals/palette/profiles.md#a-newer-version-of-a-profile). |
| `gone` | A version that Palette no longer holds. Its document answers HTTP 404, so strata cannot read the other versions. `verify` says that the record is gone. The exit does not change. |
| `not checked` | A version that strata cannot read. The line under it gives the error, and the exit is `2`. |

## The move to the newest profile version

For a profile version that is behind, `bump to` names what a move to the newest
version does, as for a pin:

```text
{{#include ../output/behind-profile-move-lines.txt}}
```

| Rule | What it says |
| --- | --- |
| The comparison | Strata compares the two versions, as `compare <name>@<held> <name>@<newest>` does. The line gives the impact level of the comparison, and each change flag of its packs, in the order of the legend. Strata adds no rule of a change. See [What the move changes](../use-cases/newer-profile.md#2-what-the-move-changes). |
| No question to Palette | Strata does not ask Palette about the move of a profile. To ask Palette about the move of a cluster, run `strata compare cluster:<cluster> <name>@<newest> --repave`. See [Ask Palette if the change repaves](./compare/repave.md). |
| Two checks of the move | A line names each required variable with no default value that the newest version adds. Palette refuses an update that gives such a variable no value, with `InvalidVariable`. Another line names a move of Kubernetes that skips a minor version. See [The checks of a profile move](../reference/cases/behind.md#the-checks-of-a-profile-move). |
| A comparison that fails | It makes the profile version `not checked`. The line under it gives the error, and the exit is `2`. |

## The newer profile version that carries a newer pack

```mermaid
flowchart LR
    pack["1. A new pack version in the registry"] --> version["2. A new profile version pins it"]
    version --> cluster["3. The definition of a cluster pins that profile version"]
```

Here the registry published `csi-aws-ebs` 1.66.0 and `cert-manager` 1.22.0
after the publish of `aws-stack@1.1.0`, and each pin says how far the change went:

```text
{{#include ../output/behind-carrier-lines.txt}}
```

| Level | What the line says |
| --- | --- |
| 1. The pack | The line of the pin names the newer versions of the pack in the registry. |
| 2. The profile version | `aws-stack@1.1.0 carries pack:csi-aws-ebs@1.65.0` names the newest version of the profile that pins a newer version of the pack. The version of the pack can be between the pinned version and the newest one, as 1.65.0 is here. The ref of the pack names no registry, because the newer version can take the pack from another registry. `no newer version of aws-stack@1.0.0 carries a newer version of the pack cert-manager` says that the change stopped at the registry. |
| 3. The cluster | The lines `pinned by` name the records that pin the old version. When a newer profile version carries the pack, the definition of the cluster is the step that waits: move it to that profile version. |
| The rules | See [The carriers](../reference/cases/behind.md#the-carriers). |

## One pack

`--pin k8s/kubernetes` reports the pins of one pack, and the summary counts the
pins of the pack alone:

```text
{{#include ../output/behind-pin.txt}}
```

| Rule | What it says |
| --- | --- |
| The key | The layer and the name, such as `k8s/kubernetes`. Strata reads the records first. It reads that pack and no other pack. For each pin that is behind, it compares the move and asks Palette about it. |
| The lines | The records pin two versions of the pack, and one is behind. The lines under a pin are as in the report for all packs. |

## Palette accepts the move, or refuses it

For each pin that is behind, `behind` asks Palette about the move to the newest
version:

```text
{{#include ../output/behind-refused.txt}}
```

| Line | What it says |
| --- | --- |
| `bump to` | It says what a move does. It does not say that Palette takes the move. Palette can refuse a move: see [The upgrade dependency](../internals/palette/validate-routes.md#the-upgrade-dependency) for the rule. |
| `palette accepts` | Palette gives no error for the packs of the move. The route does not check the version of Kubernetes, so a line of strata can come first: see [A move that skips a minor version](../reference/cases/behind.md#a-move-that-skips-a-minor-version). |
| `palette refuses: <code> on cluster <cluster>` | Palette gives the error `<code>`, and names the cluster in its message. Two clusters or more read `on clusters <a> and <b>`. `DependencyPackUpgradeNotSupported` is the code of a move that the pack does not allow. |
| `palette refuses: <code> for pack <pack>: <message>` | The message names no cluster that runs the version, so the line gives the message of Palette. |
| `palette gave no answer: <message>` | A request failed, or strata did not ask a record of another project. The pin stays behind, and the exit does not change. See [What behind asks Palette](../reference/cases/behind.md#what-behind-asks-palette). |

## In a script

`--json` writes [`strata-behind/1`](../reference/documents.md#strata-behind1):

```text
{{#include ../output/behind-json.txt}}
```

## What to expect

| Exit | Meaning |
| --- | --- |
| `0` | No pin and no profile version is behind. |
| `1` | A pin or a profile version is behind. |
| `2` | Strata could not check a pin or a profile version, or could not read a record: see [A pin that strata cannot check](../reference/cases/behind.md#a-pin-that-strata-cannot-check). |

| Subject | What to expect |
| --- | --- |
| The records | Record files, or quoted patterns such as `'releases/**/*.json'`: strata expands them. A record gives the pins of its packs. The record can be of a profile, a cluster, an edge host, a cluster group, an app profile, or a pack. |
| The reads | See [The reads of behind](../reference/cases/behind.md#the-reads-of-behind). |
| `behind` and `verify` | Behind is a decision, and not an error, so run `behind` apart from `verify`: the two fail for different reasons, and need different people. |
| A scheduled job | A scheduled job that keeps one issue open for each pack that is behind is [Upstream issues](../automation/upstream-issues.md). |

## Options

The help of the command:

```text
{{#include ../output/help-behind.txt}}
```

| Option | What it does |
| --- | --- |
| `--since <file>` | Each pin names the newer versions that the previous run did not know: see [What arrived since the last run](../reference/cases/behind.md#what-arrived-since-the-last-run). |
| `--no-impact` | It skips the comparison of each bump and the question to Palette: see [The reads of behind](../reference/cases/behind.md#the-reads-of-behind). |
| `--pin <layer>/<name>` | It reports one pack: see [One pack](#one-pack). `--pin` and `--no-impact` cannot go together. |
| `--pre-release` | It names a pre-release as a newer version of a pin or of a profile version that is not a pre-release: see [A pre-release](../reference/cases/behind.md#a-pre-release). |
| `--behind-only` | It shows only the rows that are behind, or that strata could not check: see [Only the rows that are behind](#only-the-rows-that-are-behind). |
| `--project <uid>`, `--project-name <name>` | It gives the project of a record from tenant scope, which names no project. Strata reads a record that names a project in that project. `--project ''` is tenant scope. See [The project](../configure.md#the-project). |
| `--format`, `--json`, `--compact`, `--color`, `--no-color`, `-q` (`--quiet`) | The output options that each report command takes: see [Output formats](./index.md#output-formats). |
