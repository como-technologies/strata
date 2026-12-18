# More cases of `strata verify`

[`strata verify`](../../commands/verify.md) shows one example for each point. This page gives
the other cases, each with its output.

## The end of a verdict

A verdict of a cluster record names `cluster <c> running <v>`. A verdict of an
edge host record names `<v> on edge host <h>`. A verdict of a cluster group
record names `<v> pinned by cluster group <g>`. A verdict of a pending record
names `<v> pending for cluster <c>`, as the heading of `compare` does. A verdict
of a cluster that applies no profile names `cluster <c>`.

`--allow-no-digest` accepts a pack with no upstream digest. The verdict is `OK`,
the exit is `0`, and the report still names the pack in a `note`. A manifest
pack has no archive, so it never makes a record `UNVERIFIED`. See
[The content digest](../../internals/hashes.md#the-content-digest).

A pack whose values hold `********` gets a `note` and a line `masked: <path>`
under the pack. The note does not change the verdict or the exit. See
[A secret changes in a pack value](../../use-cases/masked-value.md).

Each verdict of a cluster record ends with `; N variable value changed` when the
cluster gives a variable another value than the record holds.

A verdict of a cluster, edge host, or cluster group record ends with the state
of the object. It does so when the state is not one of these:

- `Running` for a cluster.
- `in-use` for an edge host.
- Active for a cluster group.

The ending looks like `; the cluster is Deleting`, `; the edge host is ready`,
or `; the cluster group is inactive`. The state does not
change the verdict or the exit. With many records, the line ends with `; the
state is <state>`.

A record whose packs are in another order now is `DRIFT`, with `no packs
changed, the packs in another order` in the summary line. The order is content:
see
[What Palette does](../../internals/palette/clusters.md#the-order-of-the-profiles-of-a-cluster).

A renamed tag in place is `DRIFT` too, with the result `SAME CONTENT` and no
node impact. It changes no build, but it edits a published version. See
[One pack build under two tag names](../../use-cases/tag-name.md).

For a cluster record, strata reads each profile that the cluster runs, one
request for each. See [A version bump overwrites a version](../../use-cases/overwritten.md).

## The diff of a drift

`--full` adds the unified diff of the values and of each changed manifest, as
`compare --full` does. It also marks each value that came with the new version
of its pack: see
[The values that came with the new version](../impact.md#the-values-that-came-with-the-new-version).
The drift of
[A record that drifted](../../commands/verify.md#a-record-that-drifted) changed
one value.

The excerpt keeps the lines that `--full` adds:

```text
{{#include ../../output/edited-verify-full.txt}}
```

[The look of each line](../formats.md#the-look-of-each-line) gives the
place of the verdict. A record that did not drift has no diff to add.

With `--json`, `--full` adds the field `unified` to each changed pack: see
[See the full diff](../../commands/compare/versions.md#see-the-full-diff). With many records, or
with `--summary`, `--full` changes the JSON alone. The row of a record that
drifted holds `unified` in its `diff`.

This filter lists the packs that have it:

```text
{{#include ../../output/edited-bulk-full-json.txt}}
```

The terminal summary and the markdown table do not change.

## A record of a draft

`verify` of a record of `<ref>@draft` compares the draft with the published
version. Before the publish, it reports `DRIFT`: `published version
<name>@<version> differs from the draft recorded <time>`. After the publish, it
verifies: `published version <name>@<version> holds the draft recorded
<time>`. See
[Review a draft before its publish](../../use-cases/draft.md#4-after-the-publish-the-version-holds-the-draft).

A version that nobody published has only its draft. Its record is a record of
the draft, with no `@draft` in the ref, and `verify` gives it the same verdicts.

## The lines of `--who`

[Who changed it](../../commands/verify.md#who-changed-it) shows `--who` on a
record that drifted.

Each line gives the time, the actor, the actor type, and the action, oldest
first. The actor is the name of a person, or the name of a Palette service,
such as `system`. The actor type and the action are as Palette gives them.
When Palette logs a summary of the change, the line ends with it. When a
person added a note to the entry, the line ends with `; note: <note>`. When the
log holds no write since the record, the line is
`who: no audit entry since the record`.

`--who` prints each entry of the log once, also when two pages of the log give
the same entry.
[The look of each line](../formats.md#the-look-of-each-line) gives the
place of the writes and of the verdict.

For a cluster record, strata reads the log by the uid of the cluster alone, with
no kind. Palette logs the create and the delete of a virtual cluster under the
kind `virtualCluster`, and not `spectrocluster`. The uid finds the entries of
both kinds.

For a cluster record, the write that overwrote a version that the cluster runs
is an entry of the profile, and not of the cluster. So strata also reads the log
of each profile in `profilesOverwritten`.

The line of a write to another object names the kind and the name of that object after the action:

```text
{{#include ../../output/overwritten-cluster-who.txt}}
```

`--json` puts the same entries in `verify.who`, with the fields of
[`strata-diff/1`](../documents.md#strata-diff1):

```text
{{#include ../../output/edited-verify-who-json.txt}}
```

`auditUid` names the entry, and `GET /v1/audits/{auditUid}` reads it again. An
entry carries no request id.

## When strata cannot read the log

When strata cannot read the audit log, the verdict stays. The status and the
exit code are those of a check without `--who`. The output has the line
`who: not read: <the error>`, and a note on standard error gives the same error.

Here the key has no `audit.list`, so Palette answers HTTP 403 with `AccessDenied`:

```text
{{#include ../../output/edited-verify-who-denied.txt}}
```

For an answer of Palette, the error gives the status, then the code and the
message of Palette. For a request that did not complete, it gives the message of
the request. With many records, the line of a drifted record ends with
`; who: not read: <the error>`.

`--json` gives `verify.whoError` in place of `verify.who`. It keeps
`HTTP <status>: <body>`, with the body as Palette sent it:

```text
{{#include ../../output/edited-verify-who-denied-json.txt}}
```

## When it changed

The document of a profile, an app profile, a cluster, an edge host, or a
cluster group gives the time of its last change,
`metadata.lastModifiedTimestamp`.

So a `DRIFT` verdict ends with `; Palette last changed it <time>`, with no more requests:

```text
{{#include ../../output/edited-verify-verdict.txt}}
```

`--json` gives the time in `verify.lastModified`, for each record, whatever
its status. With many records, each entry of `records` gives it in
`lastModified`. The time is of the last change of the document. `--who` names
the writes.

A pack record gives no time. The pack listing gives the create time of a pack
in `metadata.lastModifiedTimestamp`, also when the content under the version
changes. See
[What a registry answers about a pack](../../internals/palette/packs.md#what-a-registry-answers-about-a-pack).

## Many records

[Check many records](../../commands/verify.md#check-many-records) shows the
terminal lines.

With `--json`, the document has the summary of the records:

```text
{{#include ../../output/edited-bulk-json.txt}}
```

A row names the record in the words of the heading of `compare`. So the row of
a cluster record names the cluster, and a record of two or more profiles gives
their count.

The JSON gives these words in `subject`, and keeps the joined `name` and `version` of the record:

```text
{{#include ../../output/cluster-all-profiles-summary.txt}}
```

## The sync of the registry of a pack record

Palette keeps a copy of each registry. A sync job reads the registry and
refreshes the copy. `verify` of a pack record compares the record with that
copy, and not with what the registry serves now.

So the verdict of a pack record ends with the last sync of the registry:

```text
{{#include ../../output/pack-verify.txt}}
```

- `; the last complete sync of the registry started <time>`: the last sync
  completed. The time is when that sync started, not when it completed.
- `; a sync of the registry is in progress since <time>, and the last complete
  sync of the registry started <time>`: a sync runs now. The copy is the copy
  of the last complete sync until the sync that runs completes.
- `; the last complete sync of the registry started <time>; the last sync of
  the registry failed: <message>`: the last sync failed. The message is
  from Palette. The copy is the copy of the last complete sync, so `OK` says
  only that the copy did not change.
- `; the recovery of the sync is <state>: <message>`: a sync stopped before
  its end, and Palette recovers it. The state is `Interrupted` or
  `Recovering`. This note can follow each of the notes above.
- No note: the registry does not sync, or Palette does not give the sync status.

A sync can stay in progress for a long time. Then the copy can be much older
than the time of the sync that runs. See
[The sync of a registry](../../internals/palette/packs.md#the-sync-of-a-registry).

The sync status is a note beside the verdict. When Palette answers the sync
request with a 5xx, or the request does not complete, strata writes a note to
stderr. It gives the verdict with no sync note. The status and the exit of the
verdict do not change: an unchanged pack is `OK` and exits `0`.

With many records, the line of a pack record ends with the same note. `behind`
ends the line of a pin that is current with the same note, when the last sync
of the registry did not complete. See
[A pin that is current against an older copy](./behind.md#a-pin-that-is-current-against-an-older-copy).

`--json` puts the same in `verify.registrySync`, with the fields of [`strata-diff/1`](../documents.md#strata-diff1):

```text
{{#include ../../output/pack-verify-json.txt}}
```

When strata cannot read the sync status, `verify.registrySync` is absent, and
`verify.registrySyncError` gives the reason, such as `HTTP 500: <body>`. Strata
sends one request for each pack record: the summary listing of the registries
of the type of the pack. See
[Other reads](../palette-api.md#other-reads).

## The object of the record

A record names an object: a profile version, a cluster, an edge host, or a
cluster group. `verify` says when that object changed its state, went, or took
another name. Here the cluster `payments` goes.

It still runs the recorded copy, so the record is `OK`, with exit `0`, and the verdict names the state:

```text
{{#include ../../output/verify-state.txt}}
```

After the delete, Palette keeps the document of the cluster, with the
state `Deleted` and the time of the delete. See
[What Palette does](../../internals/palette/clusters.md#a-deleted-cluster).

The verdict of the deleted cluster is `DRIFT`, with exit `1`, and each pack of the record is `REMOVED`:

```text
{{#include ../../output/verify-deleted.txt}}
```

A person renames the profile `aws-stack` to `aws-stack-legacy`, and the uid and the version stay:

```text
{{#include ../../output/verify-renamed.txt}}
```

Exit `1`. A rename is not an overwrite: the uid names the same version.

Over many records, each line says the same:

```text
{{#include ../../output/verify-objects-bulk.txt}}
```

## The tiers of a cluster record

`verify` of a cluster record reads the tiers that the record carries again. The
report names each tier that changed. See
[More of the cluster than its release](../../commands/snapshot/cluster.md#more-of-the-cluster-than-its-release).
The verdict follows the release alone, so a changed tier does not make a record
`DRIFT`. A record written before the tiers carries none, and verifies as before.

A record of a cluster group carries the `policy` tier of the group. See
[The config that a cluster group gives](../../commands/snapshot/other-objects.md#the-config-that-a-cluster-group-gives).
A record of a later release can carry a tier that this release does not know.
Palette gives strata no such tier, so `verify` does not compare it, and a note
names it. See
[A value that strata does not know](../compatibility.md#a-value-that-strata-does-not-know).

## Each kind of record

`verify` reads again what the record names, in the way that it was taken:

| Record | Read again |
| --- | --- |
| a profile version | the profile uid |
| a cluster | the cluster uid, and each profile that it runs |
| `cluster:<cluster>@pending` | the update that waits for the cluster now. Once the cluster takes it, nothing waits, and the record verifies against the copies that the cluster runs. |
| an edge host | the edge host uid, and the manifests and variables of each profile bound to it |
| a cluster group | the group uid, and the manifests and variables of each profile that it pins |
| an app profile | the app profile uid, and its tiers |
| a pack version | the registry, and the sync status of the registry |

A tier of an app profile has no digest, so `verify` of an app profile with a
helm tier is `UNVERIFIED` unless `--allow-no-digest` accepts it. See
[An app profile is updated in place](../../use-cases/app-profiles.md).

A later release can record an object of a new kind. `verify` cannot read such
an object from Palette, so it refuses the record with `usage`. It sends no
request, and it needs no key. A record with no uid, such as the record of a
candidate, gets `no-uid` in the same way.

## What OK does not cover

`OK` says that Palette holds the content that the record holds. It says nothing
of the image behind a tag. Strata reads no registry, so it cannot see that a
vendor gave a tag another image. It says nothing of the bytes behind a chart
version either: see [What OK means for a Helm pack](#what-ok-means-for-a-helm-pack).

A pack names an image by a tag. A vendor can push a new image under that tag,
and the pack text does not change. So the record, the root, and the verdict stay
the same: `OK` and exit `0`. `compare` of the record with the version exits `0`
too, and `behind` shows pack versions alone.

Palette pulls no image, and it holds no digest of an image unless the pack text
names one. The nodes pull what the chart or the manifest names. So a tag in the
pack is not a pin. Two fixes close the case:

- Name the digest where the chart or the manifest reads it, such as the value
  `image.digest` of a chart. The root then covers the digest, and a move of the
  tag cannot change what the record says.
- Copy each image to a registry with immutable tags, and name the copy.

See [A vendor rebuilds an image under one tag](../../use-cases/image-tag.md). The
rule `image-tag-not-digest` of `strata preflight` names the case as a note. No
run shows which image a node pulls: see
[What no run covers](../../internals/palette/limits.md). The other cases that `OK`
does not cover are in
[What the root does not cover](../../internals/hashes.md#what-the-root-does-not-cover).

## What OK means for a Helm pack

For a chart, `OK` says that Palette lists the digest that the record holds. It
does not say which bytes a cluster installs. Palette keeps the first digest of
a chart, and a push again of the same version does not move it.

A person pushes one version again with other bytes, and Palette reads the
registry again. The verdict of a record from before depends on the pack:

| The pack | Type | The digest in Palette | The verdict |
| --- | --- | --- | --- |
| Content in the pack: a Spectro pack registry, or OCI of provider type `pack` | `spectro`, `oci` | The digest of the new push | `DRIFT`, exit `1` |
| A chart in a repository, synchronized: a Helm registry, or OCI of provider type `helm` | `helm`, `oci` | The first digest | `OK`, exit `0` |
| No digest: a Helm registry with synchronization off, or OCI of provider type `zarf` | `helm`, `oci` | None | `UNVERIFIED`, exit `1` |
| A manifest in the profile | `manifest` | Does not apply: the content is in the profile | `DRIFT` when the manifest changes |

The second row is the case. A cluster installs a chart by its name and version,
from what the registry serves at that time. A cluster that runs the chart keeps
the first bytes. A cluster that installs the chart later gets the new bytes. So
two clusters on one version can run different code, and the record of each says
`OK`. `compare` exits `0` too, and `behind` shows pack versions alone.

Strata reads no registry for a published profile, so it cannot see the new
bytes. The profile document carries the digest that Palette keeps. An edit of a
value or a manifest is `AUTHORED`, and `verify` says `DRIFT` for it.

Close the case at the source, or find it:

- Push each chart to a registry that refuses a push again of a version, such as
  ECR with immutable tags. The first digest is then the only digest.
- Run `strata preflight` on a cluster that attaches the profile. The rule
  `helm-digest-frozen` warns about each such pack. Its `reproduce` lines compare
  the digest in the registry with the digest in Palette. Run them by hand:
  strata reads no registry.

See [What a cluster installs of a Helm pack](../../internals/palette/packs.md#what-a-cluster-installs-of-a-helm-pack)
and [The digest of each registry kind](../../internals/palette/packs.md#the-digest-of-each-registry-kind).
[A chart pushed again, on a cluster](../../development/live-runs.md#a-chart-pushed-again-on-a-cluster)
holds the run. For a pack with no digest, see [A pack has no digest](../../use-cases/no-digest.md).
