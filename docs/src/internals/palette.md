# What Palette does

Strata is built around the behavior of the Palette API. These pages state that
behavior, and what strata does with each part of it. The public documentation
describes each feature, and the behavior of the API under each change comes
from a live tenant: see
[The live example](../development/live-example.md). When a rule comes from the
code of Palette and not from a live run, the page says so. Each such rule that
no run checks is in
[What no run covers](palette/limits.md#what-the-source-of-palette-says).

Read these pages when you want to know why strata reports something the way it
does, or before you change how it reads a profile.

Each uid on these pages is an example. The pack names, the versions, and the
digests are real.

## The objects, and what can change each one

A registry holds pack versions. A profile version pins some of them, each with
a digest. A cluster runs its own copy of each profile version that it applies.
Each arrow in the diagram is a way that one object changes, and the label says
whether the object after it follows the change.

```mermaid
flowchart LR
  registry[("registry<br/>pack versions")]
  version["profile version<br/>pins a digest"]
  copy["cluster copy<br/>of the version"]
  record[("record<br/>strata")]
  registry -- "a push again: the profile keeps its digest" --> version
  registry -- "a floating tag moves: a profile with the values of the pack moves" --> version
  version -- "an edit in place: a notification opens" --> copy
  version -. "snapshot, verify" .-> record
  copy -. "snapshot, verify" .-> record
  macro["macro value"] -- "a new value: no notification, no audit entry" --> copy
```

| Page | What it holds |
| --- | --- |
| [Packs and registries](palette/packs.md) | The digest on each pack reference, the digest of each registry kind, a pack pushed again, tag names, what a registry answers, pack states, and what a cluster installs of a Helm pack. |
| [Profiles](palette/profiles.md) | Edits in place, the audit log, version bumps, the lock of a cluster template, and macros. |
| [Clusters](palette/clusters.md) | The copies that a cluster holds, the order of its profiles, and the tiers of a cluster record. The cluster listing, the pods of a cluster, and a cluster on GCP. |
| [What no run covers](palette/limits.md) | The behaviors that no live run shows, and where the answers come from. |

A cluster profile is a set of layers, kept in the order given. The layers come
from the environment: on AWS they are an OS, Kubernetes, a CNI, a CSI, and
add-ons, and other environments use fewer. An add-on profile is a profile of
add-on layers alone, which a cluster runs beside its cluster profile; a cluster
can run several of them. Each layer is a pack with a version, values, and the
digest that Palette lists for it.

A cluster runs its own copy of each version that it applies. An edge host and a
cluster group hold their own copies too, and an app profile is a version with
no publish step. Strata records each of them, and each pack version in a
registry.

## The features of Palette, and what strata adds

[Where each part belongs](../boundary.md) gives the rule that puts each part in its
place. Each row is a feature of Palette, the question it answers, and the question
that strata adds beside it. Strata does not answer the first question again.

| Palette feature | It answers | What strata adds |
| --- | --- | --- |
| [Update notifications](https://docs.spectrocloud.com/profiles/cluster-profiles/modify-cluster-profiles/update-cluster-profile/) | Is the cluster behind its profile? "Cluster profile changes will generate an update notification on all the clusters that are created from the profile." | Does the content of the cluster match the release that the team approved? A value that a person sets on a cluster ([Update a cluster](https://docs.spectrocloud.com/clusters/cluster-management/cluster-updates/)) is a change of the cluster and not of the profile, so no update waits for it: see [Behind is not different](palette/clusters.md#behind-is-not-different). |
| [The audit log](https://docs.spectrocloud.com/audit-logs/) and [its API](https://docs.spectrocloud.com/api/v1/v-1-audits-list/) | Who changed a resource, and when. | What the content was before and after. An entry names the change, such as the packs whose values changed, and the record holds the values. `verify --who` reads the log beside the record. |
| [The lock of a cluster template](https://docs.spectrocloud.com/cluster-templates/) | "Once a cluster profile version is linked to a cluster template, that version of the cluster profile becomes immutable." | A version that no template links: "Cluster templates can be used to deploy new clusters only." A cluster that exists runs versions outside a template. The lock covers the route of the whole version, and an edit through the route of one manifest changes a linked version, so `verify` covers both ([The lock of a cluster template](palette/profiles.md#the-lock-of-a-cluster-template)). |
| [Variables in use](https://docs.spectrocloud.com/profiles/cluster-profiles/create-cluster-profiles/define-profile-variables/modify-cluster-profile-variables/) | A change to the variables of a version that a cluster uses: "you must create a new version of your cluster profile before you can modify the variables". | A change to the packs, the values, or the manifests of that version, which the update request of the API takes ([Update a cluster profile](https://docs.spectrocloud.com/api/v1/v-1-cluster-profiles-update/)). |
| [Scans](https://docs.spectrocloud.com/clusters/cluster-management/compliance-scan/) | Is the running cluster compliant, secure, and conformant, and what software does it hold? | Is the cluster the release that the team approved? That is a different question: a cluster can pass each scan and run content from outside the review of the team. |
| [Export and import](https://docs.spectrocloud.com/profiles/cluster-profiles/export-import-cluster-profile/) | A copy of a profile as a file, by hand. "During profile export, Palette masks fields that are marked as sensitive." | A copy that a job compares with Palette on a schedule. `snapshot --from-candidate` reads the export as a candidate, so an export in the repository has a root. |
| [The Terraform provider](https://registry.terraform.io/providers/spectrocloud/spectrocloud/latest/docs) | The publish of a version from code. | Whether Palette still holds what the code published. An edit through the API or the console is outside the plan. |
| [Health alerts](https://docs.spectrocloud.com/clusters/cluster-management/health-alerts/) | Is a cluster unhealthy? The alert resource of the provider takes `ClusterHealth` as its only component ([alert](https://registry.terraform.io/providers/spectrocloud/spectrocloud/latest/docs/resources/alert)). | Did a published version change? The alerts cover the health of a cluster. Until Palette has an event for it, the observer can send one: see [Alerts](../automation/observer.md#alerts). |

Palette has an [Argo CD pack](https://docs.spectrocloud.com/integrations/packs/?pack=argo-cd),
which runs the applications of a cluster from Git. The profile itself is what
strata records in Git.

A feature that [Where each idea belongs](../boundary.md#where-each-idea-belongs)
puts in Palette does not remove strata. It makes the question cheaper. A content
digest in the API makes `verify` one request. The record stays the copy of the
approved content, whatever the content in Palette is today.

### The four things that strata adds

1. **A check that a published version still holds its content.** A published
   version can be updated after its publish: the API takes an edit of the
   packs, the values, and the manifests, and the uid and the version number
   stay. The public documentation recommends a new version for a change: "We
   do not recommend updating a currently deployed cluster profile version to
   push out changes." A version also follows the registry: a version that
   keeps the values of a pack takes a push again of that pack version, a few
   minutes after Palette reads the registry.
   [Edits in place](palette/profiles.md#edits-in-place) gives what
   a live run shows. `verify` is that check.
2. **A digest of the whole version.** The API gives each pack a digest
   ([Get a cluster profile](https://docs.spectrocloud.com/api/v1/v-1-cluster-profiles-get/)).
   The root of strata is one digest over the whole version: its packs, its
   values, its manifests, and its variables. See
   [The hashes and the root](hashes.md).
3. **A report of each difference from the approved release.** Palette tells a
   cluster that its profile changed
   ([notifications](https://docs.spectrocloud.com/api/v1/v-1-notifications-obj-type-uid-list/)).
   Strata adds three answers beside it: whether a published version changed
   since its record, whether a cluster differs from the approved release, and
   whether two clusters on one release differ. `verify` and `compare` give
   them, and the scheduled jobs of [The everyday loop](../loop.md#4-check-each-night) keep them in
   front of a person.
4. **A copy of the approved content in the repository of the team.** Palette
   exports a profile as a file by hand
   ([Export and import](https://docs.spectrocloud.com/profiles/cluster-profiles/export-import-cluster-profile/)).
   The record is that copy, written by a job, with the root, and compared with
   Palette on a schedule.

