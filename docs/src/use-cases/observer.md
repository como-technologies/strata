# The observer shows an edit in place

## The problem

A person edits a published profile version through the API, and the number of the
version stays. The scheduled job of `strata verify` in your pipeline finds the edit at
its next run, and it opens an issue. Between the edit and that run, a new cluster can take
the edited content. See [A published version is edited in place](./edited-in-place.md).

The observer runs in the cluster and checks every 15 minutes. It also keeps a page
that answers three more questions: who made the edit, whether this cluster took it,
and which pins have newer versions. It does this with the `strata` commands that
the other pages show, and it adds no rule. The page shows the text of each diff, and a
button asks Palette about a move in step 5. An optional read of the pods adds a
fourth question in step 6: which digest each tag runs. An optional alert in step 7
sends a message to a webhook when a finding opens.

In this example, `dev` has `aws-stack@1.0.0` and `aws-stack@1.1.0`. The cluster
`payments` runs `aws-stack@1.0.0` and the add-on profile `platform-addons@1.0.0`.
The cluster `ledger` runs `aws-stack@1.1.0`.

**Who runs this.** The observer runs it in the cluster, and a person opens the
page. [The observer](../automation/observer.md) gives the install.

<div class="playground-demo">

`just playground observer-2` serves this tenant on this machine, with no key and
no cost. `just observer-playground` also runs the observer against it, and serves
its page. An edit in place changes the tenant, so the page has two seeds.
`observer-1` is the tenant before the edit.

</div>

## 1. The pipeline records what the clusters run

The pipeline of the team records each profile that its clusters run, and it writes
the records into the cluster as Secrets. The observer reads them as files:
`aws-stack_1.0.0.json.gz`, `aws-stack_1.1.0.json.gz`, and
`platform-addons_1.0.0.json.gz`, with `meta.json`. See
[Install with kubectl](../automation/observer.md#install-with-kubectl).

At this time, no version holds an edit. The page shows no finding.

`payments` does not run `aws-stack@1.1.0`. So its page lists that record in a fold
under the table of the profiles, as "Not on this cluster", and counts 2 profiles. See [A
version that the cluster no longer runs](../development/observer.md#a-version-that-the-cluster-no-longer-runs).

## 2. A person edits the version

A person changes the CSI reclaim policy of `aws-stack@1.0.0` from `Delete` to
`Retain`, through the API. The cluster `payments` does not have the update yet. The
next content cycle shows the edit:

```text
{{#include ../output/observer-once.txt}}
```

Exit `1`, as with `strata verify`. The finding has the kind `published-changed`.
It names the pack `csi/csi-aws-ebs`, the impact, and who made the write. The
`firstSeen` time is the end of the first cycle that found it.

`clusterCopy` of the profile is `same`: the copy that Palette holds for `payments` has
the content of the record. The edit reaches that copy only when somebody accepts the
update.
[Read the two verdicts as a pair](./edited-in-place.md#read-the-two-verdicts-as-a-pair)
gives the choices for each case.

The page also lists the pins that have newer versions. They are not a fault, and
the page keeps them neutral:

```text
{{#include ../output/observer-newer.txt}}
```

See [The registry has newer versions](./behind.md).

## 3. A cluster differs from its release

The cluster `ledger` runs `aws-stack@1.1.0`, and a person changed the copy that Palette
holds for the cluster. The observer for `ledger` checks each record, so it reports the
edit of `aws-stack@1.0.0` too:

```text
{{#include ../output/observer-ledger.txt}}
```

The finding `cluster-differs` says that the copy of the cluster differs from the
record. See [A cluster does not run its release](./cluster-release.md).

## 4. Read the page

A person opens the page with a port-forward:

```bash
kubectl -n strata-observer port-forward deploy/strata-observer 8080
```

The overview shows the finding, the newer versions, and what the check did not
cover. The page of the profile shows its two sides, its events, and its packs.
[The API of the observer](../reference/observer-api.md) names the routes that carry each of them.

The page of the pack has one card of comparison with one dropdown "Compare". The card
opens on the first side that has a change: here, "Record → Published now". It shows the
old and the new value of the reclaim policy in a table, on the tab that has the change.
A side with no change shows the splash "Undisturbed", and the page sends no request for it.

The Values tab then shows the text of the same edit as a diff block. It is the text
that `strata verify --full` prints, and the cycle reads it with `--full`:

```text
{{#include ../output/observer-text.txt}}
```

The Manifests tab shows the text of each changed, added, or removed manifest. A
control "Unified / Split" on both tabs chooses between two layouts of the same text.
Palette writes the mask `********` in place of a secret, and the text keeps it as a
placeholder.

A pack with more than 256 KiB of text for a side shows no text. The page shows the splash
"Too much rock to carry", and it gives the command `strata compare record.json ... --full`. [The
text of a diff](../reference/observer-api.md#the-text-of-a-diff) gives the rules. The
check `diff-text` of [observer.sh](../development/live-runs.md#observersh) reads the
text from the pod on a cluster that Palette built, through the port-forward.

The head of the card shows the five change flags. A lit flag is violet, and a flag that
did not light is dim. A hover, or a focus from the keyboard, shows what a flag means,
with the words of [Change flags and impact](../reference/impact.md). A lit flag that has
a tab opens that tab. `AUTHORED` opens Values, or Manifests when only a manifest changed.

The last card of the page of a profile, and of a pack, is "Check this yourself". It is
closed at first. Open it to get the commands that answer the same questions at your
terminal. Each check has a question, what the page says now, and a command with a button
Copy. The questions are:

- Get the record that this check used
- Does Palette still have this version?
- Who changed it?
- What changed?
- Does this cluster still run the record?

A pack with a newer version adds two more: "What does the move change?" and "Which newer
versions does Palette list?". The page of a profile with a newer version of the profile
adds "What does the move to the newest version change?".

The first command copies the record from the Secrets of the observer to `record.json`.
The other commands read that file. The two kinds of row need different access:

- **The first row needs `kubectl` and a role that reads Secrets.** The reader role of
  [Install with kubectl](../automation/observer.md#install-with-kubectl) gives no
  Secret. A person with only that role cannot run this row.
- **Each other row runs `strata`.** It needs the `strata` binary and a key of Palette at
  your terminal: see [Configure](../configure.md).

## 5. Ask Palette about a move

The newer versions of step 2 are not a fault. Before a person moves a pin, one more
fact helps: does Palette give an error for the move? The button "Ask Palette" answers
it. It is in the table of the newer versions. It is also on the card "Move to" of a
pack, with the label "Ask Palette about this move".

A click sends one `POST` to Palette. The observer runs `strata behind` with `--pin`,
on the record of the profile, so the question is about one pack. The answer is one of
these three:

- **Palette gave no error.** Palette checked the default values of the new version.
  It did not check the values of your team: see [Palette accepts the move, or refuses
  it](../commands/behind.md#palette-accepts-the-move-or-refuses-it). It did not check
  the minor version of Kubernetes either. Strata checks it, and the page shows the
  check beside the answer.
- **`Palette refuses: <code>`.** Palette gave an error, such as
  `DependencyPackUpgradeNotSupported`. The page shows the message of Palette and the
  clusters that it names. See [The upgrade
  dependency](../internals/palette/validate-routes.md#the-upgrade-dependency).
- **Palette gave no answer.** A request failed. The page shows the HTTP status. This
  is no finding, and it raises no severity.

The question does not check two rules of a move. Strata checks them with no request, and
the page shows each check that finds something beside each of the three answers:

- **A move of Kubernetes that skips a minor version.** The column "Palette" adds "Skips a
  minor version". The card names the rule of Kubernetes, "Kubernetes moves one minor
  version at each upgrade", and the next step, such as `kubernetes@1.36.2`. It gives no
  code of Palette. Move to that version first: see [A move that skips a minor
  version](../reference/cases/behind.md#a-move-that-skips-a-minor-version).
- **A move that adds a required variable with no default value.** The column adds "Adds a
  required variable", and the card names the variable. Give it a value at the update, or
  Palette refuses the update with `InvalidVariable`. The bump of a pack names a required
  variable only when strata gives one. A variable belongs to the profile, so `behind` names
  the variables of a move in the bump of a profile version.

The card "Move to" of a profile shows the same checks for the move to the newest version of
the profile. It needs no click. The versions cycle compares the record with that version,
and strata makes the checks with no request. The card names each check in an amber note
above its table of packs: see [The move to a newer profile
version](../automation/observer.md#the-move-to-a-newer-profile-version).

A second click on a move with an answer sends nothing. The observer asks again after
"Palette gave no answer". Nothing asks on a timer. The column "Palette" of the table
shows the short words "No error", "Refuses", and "No answer".

The checks `ask-one-post` and `ask-words` of [observer.sh](../development/live-runs.md#observersh)
test the click. `ask-one-post` runs the observer on the machine of the script, behind a
request counter. `ask-words` clicks the button on the page of the pod, on a cluster
that Palette built, through the port-forward.

## 6. Read the digest of each tag

The steps above use Palette alone. A vendor can also rebuild an image under the tag
that a pack names. Palette gets no notice, and no record changes: see [A vendor
rebuilds an image under one tag](./image-tag.md). The pods show the rebuild
when a node pulls the image.

The read of the pods is optional. It needs a role and a token, and
[The pods of the cluster](../automation/observer.md#the-pods-of-the-cluster) gives
the cost. To add it, name the component in the kustomization of the observer:

```yaml
components:
  - deploy/observer/pods
```

Apply the kustomization again:

```bash
kubectl apply -k .
```

Then open the page as in step 4.

The Images screen lists each image that the pods run. A row shows the reference, the
pack that it matches, and each digest with the number of pods that run it. An image
that matches no pack, such as an agent of Palette, shows as "no pack". Two findings
can follow:

- **`image-split`.** Pods run one tag with two digests. A new node pulled the rebuilt
  image, and the old nodes keep the old one. On cluster A of the live example, each
  new pod gets the policy `Always`. It runs the new digest, also on an old node: see
  [The pods of a cluster](../internals/palette/clusters.md#the-pods-of-a-cluster).
- **`image-moved`.** A tag runs another digest than the first one that the observer
  saw. Each pod that started runs the rebuilt image.

A finding of the pods is not a drift of the content. The pack text did not change, so
the Drift tile does not count it, and the status of the profile stays the same. The
list "Needs attention" shows it.

## 7. Send an alert when a finding opens

A page shows a finding to a person who opens it. An alert tells your team without
that visit. Palette has no event for a published version that changed. So the observer
sends a message until Palette has that event: see [Alerts](../automation/observer.md#alerts).
The send is off until you add the alerts.

Write the rules in a file in Git. This file sends a finding immediately to the team on
call, and it sends the newer versions in a weekly digest. A mute has an end date:

```json
{{#include ../../../examples/observer-alerts/alerts.json}}
```

Make the Secret with the address of each webhook, as in
[Add the alerts](../automation/observer.md#add-the-alerts). Then name the component and
the ConfigMap in the kustomization of the observer. Keep the line
`namespace: strata-observer` of that file, because the ConfigMap needs the namespace of
the pod:

```yaml
components:
  - deploy/observer/alerts
configMapGenerator:
  - name: strata-observer-alerts
    files:
      - alerts.json
generatorOptions:
  disableNameSuffixHash: true
```

Apply the kustomization again:

```bash
kubectl apply -k .
```

The nav item "Alerts" lists each rule with its state: Firing, Pending, Inactive, or
Muted. In this example, the edit of `aws-stack@1.0.0` opens a finding, and the rule
`drift` sends one message to the channel `platform-oncall`. The next cycle sends
nothing, because the finding stays open. When the version holds the content of its
record again, a check proves it, and one message tells that the finding cleared. A
cycle that failed clears nothing.

A message holds the cluster, the profile, its packs, one fixed sentence, and the time
of the first sight. It holds no value, so a channel of your team can show it.

## What to do

- Do not repair the edited version in place: that is a second edit. Publish a new
  version with the change through review. Then move the clusters to it. See
  [What to do](./edited-in-place.md#what-to-do).
- Read `who` first. It names the person and the time of the write.
- When the version holds the content of its record again, the next content cycle
  clears the finding. A new record that a review approved ends the finding too.
- A cluster that differs needs its own decision: see
  [A cluster does not run its release](./cluster-release.md).
- For `image-split` or `image-moved`, fix the pin, not the finding. Name the digest
  where the chart or the manifest reads it. Or copy each image, by digest, to a
  registry with immutable tags. See [What to do](./image-tag.md#what-to-do).
- `image-moved` clears when the first digest runs again, or when you write new records.
  `image-split` clears when each pod runs one digest.
- Give each mute an end date. Keep the file in Git, so that Git shows who muted what.
  A mute after its end date counts as no mute. Write a mute beside the rule that sends,
  with the same level, match, and news. The rule that sends works again when the mute
  ends.
- Read "Palette gave no error" as one fact, not as a promise. Palette did not check
  your own values. When Palette refuses a move, pick a closer version: see [What to
  do](./behind.md#what-to-do).
- After "Palette gave no answer", make sure that the key can read the profile. Then
  click again. The role of the key does not need more than the read role: see [The
  least role of the key](../automation/observer.md#the-least-role-of-the-key).

## Limits

- The observer sees what Palette holds. It does not see an edit on the cluster with
  `kubectl`, or the health of a workload. See [What the observer does not see](../automation/observer.md#what-the-observer-does-not-see).
- The read of the pods sees a rebuilt tag only after a pod pulls the image. It makes
  no finding when the pods pull an unchanged digest from a mirror, and that is correct. See
  [What the read catches and what it does not](../development/observer.md#what-the-read-catches-and-what-it-does-not).
- An alert starts only from a finding. With `--read-pods`, the pull of a rebuilt tag
  opens a finding, and the news `image` sends it. An observer that does not run sends
  nothing. Use the monitoring of your team to make an alert for the Deployment.
- A new pod sends the open findings again, once, because it starts with an empty state.
  So a channel can get a second message for a finding, but it never misses one.
- The check is as old as the last content cycle. The page shows the time of that
  cycle, and it shows `stale` when the cycle is more than two periods old.
- The click asks about the newest version of a pin only. The observer keeps the
  answers in memory, so a restart of the pod deletes them.
