# Where each part belongs

Strata adds four things beside Palette, and it copies none. This page states
what Palette does, what strata adds, and where each idea around strata belongs.
The diagram shows the parts, and what goes between them.

```mermaid
flowchart LR
  team["The team"]
  repo[("The repository<br/>candidates and records")]
  pipe["The pipeline of the team"]
  strata["strata"]
  palette["Palette"]
  observer["The observer<br/>in one cluster"]
  team -- "reviews and merges" --> repo
  repo -- "a merge starts it" --> pipe
  pipe -- "publishes a version" --> palette
  pipe -- "runs" --> strata
  strata -- "reads" --> palette
  strata -- "reads and writes files" --> repo
  strata -- "an exit code and a report" --> pipe
  pipe -- "a comment, an issue, or a gate" --> team
  pipe -- "writes the records" --> observer
  observer -- "runs strata on a timer" --> palette
  observer -- "a page, and an optional alert" --> team
```

## The rule that decides

A record in Git holds the content that the team approved, and a check against
Palette shows each change after the approval. The record lives outside Palette
for one reason: a copy that stays the same when the content changes is what
shows the change.

So a check that compares the content of today with the content that a reviewer
approved needs the copy from that day, and lives outside Palette. A check that
reports what Palette knows at the moment can live inside it.

## What strata adds

Strata adds four things beside Palette:

1. A check that a published version still holds its content: `verify`.
2. A digest of the whole version: the root.
3. A report of each difference from the approved release: `verify` and `compare`,
   which [the jobs of the night](./loop.md#4-check-each-night) keep in front of a person.
4. A copy of the approved content in the repository of the team: the record.

[The features of Palette](./internals/palette.md#the-features-of-palette-and-what-strata-adds)
gives what Palette gives beside each, and the question that each feature answers.

## Where each idea belongs

The ideas around strata go to four places. The test is the rule at the top of
this page.

| Place | What goes there | Why there |
| --- | --- | --- |
| The pipeline of the team | The publish. The step that writes the record. The graph of the repositories, and who pins what. The approval rules. The check that a version number is new. The policy of the impact threshold, such as a second approver for a repave. | Each one is a decision of the team, and it changes when the team changes. Strata gives the facts, and the pipeline decides. |
| Palette | A content digest in the API. A setting that locks a published version. A lifecycle of a profile version, as packs have one. A report of the clusters that differ from their release. An event when a published version changes. | Each one is a fact that only Palette has at the moment of the change. A digest calculated when the version is published costs nothing, and every tool can then use it. |
| A tool outside both | The rules that make content canonical. The impact model. Each check that compares the content of today with the content that a reviewer approved. The comments, the issues, and the gates on the code host. | The copy lives outside the thing that it is compared with, and the code host is where the team reviews. This is what strata is. |
| A service in one cluster | [`strata-observer`](./automation/observer.md). It asks the questions of the table in the introduction on a timer, for each record of your team and for its cluster. It shows the answers on a page. | It runs the `strata` binary and holds no rule about a profile. It compares Palette with the records of the pipeline, and it writes nothing to Palette. |

## The rules of the scope

Five rules decide what a new item of strata can do. The review of each item,
and of each wave, checks them.

| Rule | What it says |
| --- | --- |
| **1. Ask Palette first. Make a check only where no route answers.** | When a route of Palette answers a check before the point where the answer matters, strata and `strata-preflight` call that route. They do not copy the rule, because a copy becomes wrong when Palette changes the rule. |
| 1: no route answers | When no route answers the check before that point, strata makes the check itself. The check names Palette as the owner of the rule. [The gaps that strata fills](./internals/palette/profiles.md#the-gaps-that-strata-fills) lists each such check. An answer at the create is too late for a check of a candidate, because the team needs it before the publish. When Palette adds a route that answers the check, strata removes its own check. The review at the end of each wave reads the list for this. |
| 1: the root | Strata also keeps a check that the root needs: a change that Palette makes to the content at the create with no error. See [What the create of a version checks](./internals/palette/profiles.md#what-the-create-of-a-version-checks). |
| 1: the alerts | The alerts of the observer are a stopgap for a published version that changed, because Palette has no event for it. Palette owns the event, and strata removes the news `drift` of the published kinds when Palette adds it. The observer sends nothing about health: Palette owns that. See [An event when a published version changes](./internals/palette/profiles.md#an-event-when-a-published-version-changes). |
| 1: the pods | The read of the pods repeats no route: see [The pods of a cluster](./internals/palette/clusters.md#the-pods-of-a-cluster). When a route of Palette gives the digest that a pod runs, strata removes the read and the news `image`. |
| 1: a newer version | No route names a newer version of a profile, so `behind` orders the versions that Palette lists. See [A newer version of a profile](./internals/palette/profiles.md#a-newer-version-of-a-profile). |
| 1: a move | No validate route checks the minor step of the `k8s` layer, or a value of a required variable. Palette refuses a move that breaks either rule at the update. It also checks the minor step at the `PUT` of a draft and at the publish, for a profile version that a cluster runs. When a route of Palette checks a rule before the update, strata removes its check: see [The checks of an update](./internals/palette/profiles.md#the-checks-of-an-update). |
| **2. Do not repeat a status that Palette shows.** | Palette shows flags and states in its console, its notifications, and its audit log. A record holds one of them only when `compare`, `verify`, or `same-release` needs it to explain a difference. |
| **3. `packs` serves the records and `behind`.** | [`strata packs`](./commands/packs.md) reads the versions of a pack for a record and for `behind`. It is not a catalog of the registry. |
| **4. A check of build readiness goes to `strata-preflight`.** | Palette has no such check, so `strata-preflight` is a product of its own beside strata. It follows rule 1: it calls the validate routes of Palette, and adds only the checks that the routes do not make. [The gaps that preflight fills](./reference/preflight-rules.md#the-gaps-that-preflight-fills) lists them, and [Where preflight belongs](./internals/preflight.md#where-preflight-belongs) says why. |
| **5. Each item names its question.** | An issue names the question of [the table in the introduction](./introduction.md#the-questions-that-strata-answers) that it answers. Or it names the part of build readiness that it adds. When an item does neither, the maintainers decide before the work starts. |
| 5: two clusters | A dependency between two clusters names no question of the table. Strata answers each question for each cluster alone. It models no dependency between two clusters, such as a client on one cluster of a server on another. A change on one cluster changes no answer of the other cluster. [The boundary of a project](./development/live-example.md#the-boundary-of-a-project) shows a cluster that needs Vault on another cluster. |

## A pipeline that publishes

Strata publishes nothing, and it sends nothing about your tenants unless you
choose it: see [What strata can report](./reference/report.md).
[Bring your own pipeline](./internals/sample-pipeline.md) gives the check of
strata at each step of a pipeline that publishes.
