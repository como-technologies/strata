# More cases of `strata preflight`

[`strata preflight`](../../commands/preflight.md) shows one example for each point. This page gives
the other cases, each with its output.

The examples use the project `dev`, which holds `aws-stack@1.1.1`. The body of
the create is of an AWS cluster named `payments`, with two pools of one
`t3.xlarge`.

## The command

### `--strict`, and the last lines of the report

The last lines of the report say where `--out` wrote the reports and the world,
or that no file was written. They also say how to write the world when the run
did not.

`--strict` counts a failed probe as a failed check:

```text
{{#include ../../output/preflight-strict.txt}}
```

## The static tier and the live tier

These cases add to
[The static tier and the live tier](../../commands/preflight/tiers.md).

### The output of the static tier

The first line names the tiers that ran, and `offline` when the run read
nothing from Palette. The markdown and the HTML reports say it in the same
words.

In the output of the static tier, each rule that ran is a probe. The last line
of the scorecard says how many rules of the engine are preflight checks.
`--strict` counts each probe.

### The lines of `--verbose`

`--verbose` prints, after each check, what it ran, the answer, the time, and
the verdict: the request to Palette with its HTTP status, the command with its
exit code, or `jq over the world` for a static check. A check with one request
for each item prints one line for each request first. It is the live form of
the reproduce lines. It wins over `STRATA_QUIET`; `--quiet` wins over both.

Here `--verbose` shows what each check of the static tier ran:

```text
{{#include ../../output/preflight-verbose.txt}}
```

### A profile of another cloud type

The catalog has no rule of its own for this check, because the route answers it.
See [The validate routes](../../internals/palette/validate-routes.md#post-v1spectroclusterscloudtypevalidate)
for the refusal, and
[The checks that wait for a call of the route](../preflight-rules.md#the-checks-that-wait-for-a-call-of-the-route)
for the rule `pack-cloud-support`. The validate route refuses a profile of
another cloud type, and `palette-validate` fails with the message of Palette.

Here the body of an AWS create names a profile of the cloud type `gcp`:

```text
{{#include ../../output/preflight-cloud-mismatch.txt}}
```

### A rule over a list

A check of the first item alone passes an entity whose fault is in the second.
A request that Palette does not answer makes the check `ERROR`, and the report
keeps the requests up to that one.
[The rule format](../preflight-rules.md#a-request-for-each-item) states `each`.

`--verbose` prints one line for each request, then the line of the check with the count of its requests:

```text
{{#include ../../output/preflight-each-verbose.txt}}
```

### A rule over the list of an account

`instance-offering` fails for each pool whose type names a zone of the pool in
`nonSupportedZones`. It also fails for a pool whose type the region does not
list. One request answers every pool. The rule reads `null` in
`nonSupportedZones` as no zone.

Here the same pools as in
[A rule over the list of an account](../../commands/preflight/tiers.md#a-rule-over-the-list-of-an-account)
use `t3.large`, and they pass in that zone:

```text
{{#include ../../output/preflight-offering-null.txt}}
```

`ssh-key-pair` fails when `sshKeyName` of the entity is not in the list of the
account. The rule applies to EKS, and the list routes say why.

Here the entity of an EKS cluster names a key pair that the account lacks:

```text
{{#include ../../output/preflight-ssh-key.txt}}
```

`static-subnets` reads the VPCs of the region. It fails a subnet that no VPC
lists. It also fails a subnet in another VPC, and a subnet in another zone than
the pool says.

Here the pools say that `subnet-0bbb` is in `us-east-2a`:

```text
{{#include ../../output/preflight-subnets.txt}}
```

`sg-name-collision` reads the security groups of the VPC. It fails when a group
has the name that Palette gives to a group of the cluster.

Here an earlier cluster of the name `payments` left `payments-node`:

```text
{{#include ../../output/preflight-security-group.txt}}
```

### A rule that reads Palette and the cloud

Some rules need a fact that Palette lists, and a fact that only the cloud gives.
`aws-quotas`, `gcp-quotas`, and `azure-vcpu-quota` count the vCPUs of the pools
from the field `cpu` of the instance type route. They compare the sum with the
quota that the tool of the cloud reads, because no route of Palette lists a
quota. These rules are in the `cloud` tier. They need the key and the tool, and
the report shows the command and the request.

The request has the query
`cpuGtEq=0&memoryGtEq=0`, so the route lists the small types too. A pool whose
type the route still does not list fails the rule. The message names the pool and
the type. [The rule format](../preflight-rules.md#a-read-of-palette-before-the-command)
states the key `palette` of the check.

### A rule over the property route of a cloud

`gcp-properties` sends the project, the region, and the zones of the pools to
`POST /v1/clouds/gcp/properties/validate`. It fails when Palette refuses them.
The console calls this route on a GCP create, and not on a GKE create. See
[The property routes](../../internals/palette/validate-routes.md#the-property-routes)
for what the route reads.

Here the body of a GCP create passes, and `--verbose` shows the request:

```text
{{#include ../../output/preflight-gcp-properties.txt}}
```

The `reproduce:` lines of a failed rule read the project and the zones with
`gcloud`.

## The report

These cases add to [The report](../../commands/preflight/report.md).

### The body that strata makes from a cluster

For `cluster:UID`, strata makes the body of `entity.json` from the cluster. It
holds the name, the labels, and the annotations, the cloud config, the pools,
and the values of the packs of each profile.

### The fix and the confidence in each form

The terminal, the markdown, and the HTML form write a failed rule with the same
fix, as `fix: <text> (<owner>)`. A rule that is not checked, or that gave an error,
found no fault, so it shows no fix. The three forms write the confidence of a rule
in the same words: `catch <rate>, clean <rate>`.

### The files of a reproduce line

A reproduce line names the folder of `world.json` and `entity.json`. It writes
`request.json` and `body.json` into that folder, beside the values, and not into
the current directory. `request.json` is a body for a validate route, and
`body.json` is the answer of Palette. Strata does not read an answer for a
value, so it keeps both files in the one place that holds the values.

### The values in a message

The message of an error holds the start of the body of the answer. This is
so for a check of Palette, and for an exec check that reads Palette before its
command. Strata writes the marks into the body before it cuts the body. So the
cut leaves no part of a value.

The mask matches whole values only. A text is part of a longer word when a
letter or a digit touches it. A `-`, `_`, `.`, `/`, `:`, or `@` beside it counts
as a letter when a letter or a digit is on its other side. So the
value `3` gets a mark in `size 3` and in `'3'`, and not in `t3.xlarge`,
`HTTP 403`, or `10.0.0.3`. A word that is the same as a value gets the mark
too, also when it comes from another field. A value with no letter and no digit
gets no mark, such as the mask `********` of a sensitive variable.

The lines of `--verbose` go to standard error, and they can hold a value of a
variable. In a job, they go to the log: see
[The files of the job](../../automation/preflight.md#the-files-of-the-job).

## The rules and the custom probes

These cases add to
[The rules and the custom probes](../../commands/preflight/rules.md).

### The rules as JSON

`--rules --json` gives the same list as a document, with the check of each rule, so a pipeline reads the catalog without this book:

```text
{{#include ../../output/preflight-rules-json.txt}}
```

### A rule id that is not in the catalog

`--rule ID` runs only the rule with that id. Give it again for more rules.
An id that is not in the catalog is a `usage` error with exit `2`, and strata
sends no request. The message names the id and tells how to list the ids. A rule
that left the catalog is such an id. See [the checks that the route answers](../preflight-rules.md#the-checks-that-the-route-answers).

Here the id is not in the catalog:

```text
{{#include ../../output/preflight-rule-unknown.txt}}
```

### A rule that reads a list

A rule that reads a list has an `each` in its check. The check of Palette makes
one request for each item of that list.

Here the edge host rule reads each host of each pool:

```text
{{#include ../../output/preflight-rules-each.txt}}
```

### A file of probes that strata refuses

Strata reads the file before the first request. A file with a program that
cannot run fails with the kind `catalog` and exit `2`. Such a program does not
compile, reads `$item` where the check has no item, or nests more than 64
levels. See
[A request for each item](../preflight-rules.md#a-request-for-each-item).

A file with a `fix.owner` that is not one of six values fails in the same way. The values are
`palette`, `provider`, `lab`, `strata`, `operator`, and `none`. Release 0.27.0 accepted any text.
Use `operator`, and name the team in the text of the fix. See
[Release 0.28.0](../compatibility.md#release-0280-changes-that-need-action).

A level is a bracket, an `if`, a `def`, or an operator in a chain such as
`a | b | c`. The words `and`, `or`, `try`, `catch`, `reduce`, `foreach`, `as`, and
`label` are operators too. A comment is no level. The programs of the catalog
have fewer than 32 levels.

## The watch

These cases add to [The watch](../../commands/preflight/watch.md).

### When the watch ends

The watch ends at the first counted failure, with the event that shows the
fault. It also ends when the cluster is `Running` with each counted rule passed,
or at `--limit`. It ends too when the cluster is in the state `Error`, or when
Palette deletes it: the state is `Deleted`, or `metadata.isDeleted` is true. A
counted failure is a rule of severity `fail` at the preflight level, or any
failed probe with `--strict`. Any other failed probe, or a warning, is in the
report, and the watch continues.

With `--out` and `--world`, `world.json` holds the last reading: the conditions
and the events the rules saw. A build that cannot finish stops in minutes, not
at the timeout of the client.

### A cluster that Palette marks as deleted

A deleted cluster gives exit `0` when no counted rule failed, and the last line
of the report says that the cluster is gone.

The same holds when `metadata.isDeleted` is true and the state is still `Running`:

```text
{{#include ../../output/preflight-watch-is-deleted.txt}}
```

### A cluster in the state `Error`

A cluster in the state `Error` ends the watch too, and this run has no `--limit`:

```text
{{#include ../../output/preflight-watch-error.txt}}
```

The watch rules of these outputs are probes, so no counted rule ran, and the
last line starts with `NOT COUNTED`. See
[The static tier](../../commands/preflight/tiers.md#the-static-tier-no-key-no-network).

### The lines of `--verbose` in a watch

At each reading, `--verbose` prints the three requests of the reading and what
they gave. It also prints each condition that changed, each new event, and one
line for each rule. Before the first reading, it prints the program of each
rule. A condition or an event can hold a control character. The line shows it
as a visible escape: see
[A control character of a text of Palette](../formats.md#a-control-character-of-a-text-of-palette).

On a terminal, the lines have the colors of the report. `--no-color`, or
`NO_COLOR` with a value, removes them, and a stream to a file has none.
`--color always` keeps them through a pipe, for a `tee` to a log and a terminal.
`--color never` is `--no-color`.
[Colors](../formats.md#colors) gives the order.

## Confidence and promotion

These cases add to
[Confidence and promotion](../../commands/preflight/promotion.md).

### A rule that no run proved on the release

A rule that no run proved on the release is a probe. When its level is
`preflight`, the advice is `demote`, and the exit code is `1`. A rule whose
`releases` range does not include the release has no entry, because no run can
prove it. The report gives the number of older runs for each rule and engine, as
`older runs` in the text and `olderRuns` in the JSON.

### After an upgrade of Palette

A company keeps its own probes and its own ledger. Runs on `4.11` promoted the
rule `example-region`, so it is a preflight check on `4.11`. After Palette
upgrades to `4.12`, no run proves the rule on `4.12`.

The rule is a probe, and the level `preflight` is `demote`:

```text
{{#include ../../output/preflight-promotion-upgrade.txt}}
```

The gate stays at exit `1` until a person acts. A person changes the field
`level` of the rule to `probe`, or runs the test plan on `4.12`. Add the run to
the ledger, with `release: "4.12.0"`.

The rule is then a preflight check on `4.12`, and the report still gives the older run of `4.11`:

```text
{{#include ../../output/preflight-promotion-run.txt}}
```

[The rule format](../preflight-rules.md#the-ledger) states the ledger.
