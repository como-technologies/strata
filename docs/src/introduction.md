# strata

Spectro Cloud Palette builds a cluster from a published profile version, and a
published version can be updated after its publish. A team that approves a release
by its name needs a way to hold the name to its content, and to see each later change.
Strata keeps that content in a **record** in your repository, and checks Palette
against it at each step of the life of a release.

## Where to start

1. [Install](./install.md) strata, [configure](./configure.md) it, and do the
   [quick start](./quickstart.md).
2. [The everyday loop](./loop.md) says when to use strata, how to start, and what a
   day holds.
3. [One change, start to end](./walkthrough.md) follows a release through the pull request,
   the merge, the publish, a build, each night, and the delete of a version.
4. [Where each part belongs](./boundary.md) says what Palette does, and what strata
   adds.
5. [Use cases](./use-cases/index.md) holds one page for each problem, such as
   [Can Palette build this cluster?](./use-cases/stop-a-build.md).

## The model

A solid arrow is somebody else, and a dotted arrow is strata, which publishes
nothing.

```mermaid
flowchart LR
  candidate[("candidate<br/>YAML in git")]
  record[("record<br/>JSON in git")]
  pack["pack version"]
  version["profile version"]
  cluster["cluster, edge host,<br/>or cluster group"]
  candidate -- "your pipeline publishes" --> version
  pack -- "a profile pins it" --> version
  version -- "each holds a copy" --> cluster
  candidate -. "snapshot --from-candidate" .-> record
  version -. "snapshot" .-> record
  cluster -. "snapshot, or a set: tag: or filter:" .-> record
  pack -. "snapshot pack:" .-> record
  record -. "verify, behind" .-> version
  record -. "verify" .-> cluster
  record -. "verify, behind" .-> pack
  record -. "compare" .-> cluster
```

Strata calls a published profile version a **release**, and Palette names it by
its name and its number. A **candidate** is the version as YAML before Palette has
it. A **record** holds the hashes of an object that Palette holds. You choose where
to keep the two files. The **root** is one digest of the content of a version. Two
versions with the same root are the same release, whatever their names, their uids,
or the project that holds them.

A candidate and the published version give the same root. So `same-release` shows
that Palette holds the version that a reviewer approved, by its content and not by
a tag or a name. [The objects](./internals/palette.md#the-objects-and-what-can-change-each-one)
says what a profile, a pack, and a copy hold.

## The questions that strata answers

| Question | Command |
| --- | --- |
| What changed between two versions? | [`strata compare A B`](./commands/compare.md) |
| Does Palette still have the version that I recorded? | [`strata verify record.json`](./commands/verify.md) |
| Who changed it? | [`strata verify record.json --who`](./commands/verify.md#who-changed-it) |
| Do dev and prod have the same release? | [`strata same-release dev.json prod.json`](./commands/same-release.md) |
| Does this cluster run its release? | [`strata compare record.json cluster:NAME`](./use-cases/cluster-release.md) |
| What does the update that waits for a cluster change? | [`strata compare cluster:NAME cluster:NAME@pending`](./commands/snapshot/cluster.md#what-a-waiting-update-changes) |
| Does this change replace the nodes? | [`strata compare cluster:NAME B --repave`](./commands/compare/repave.md) |
| What changed between two pack versions? | [`strata compare pack:NAME@A pack:NAME@B`](./use-cases/pack-versions.md) |
| Does the registry have newer versions of what we pin? | [`strata behind 'releases/*.json'`](./commands/behind.md) |
| Does Palette have a newer version of the profile that we run? | [`strata behind 'releases/*.json'`](./commands/behind.md#newer-versions-of-a-profile) |
| Which clusters are production? | [`strata snapshot filter:production --dir fleet`](./use-cases/fleet.md) |
| Can I delete this version? | [`strata consumers NAME@VERSION`](./commands/consumers.md) |
| Where does this pack version run? | [`strata consumers pack:NAME@VERSION`](./commands/consumers.md#where-a-pack-version-runs) |
| Which digest does each tag run as on this cluster? | [`strata-observer serve --read-pods`](./automation/observer.md#the-pods-of-the-cluster) |

## Try the commands of a page

Most pages use one profile, `aws-stack`, which strata builds from the pack data of
this repository: see [The profile that the pages use](./development/examples.md#the-profile-that-the-pages-use).

<div class="playground-demo">

To run the commands of a page on this machine, with no key and no cost, serve its
tenant:

```bash
just playground
```

</div>

## The rule

A release does not change after you publish it. It keeps its name, its version,
and its content. To change a release, publish a new version. `strata verify`
tells you when the content changed.
[What Palette does](./internals/palette/profiles.md#edits-in-place) names who can change
it.
