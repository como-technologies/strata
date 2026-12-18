# How preflight works

`strata preflight` answers one question before a cluster build: can Palette
build this cluster? This page states the model behind the answer: the tiers,
the two levels, the confidence of a rule, the promotion of a probe, and the
decisions that shaped the tool.

## One document, many programs

A run builds one JSON document, the world: the engine, the release, the entity
of the create, the entity before a change, a record of each profile, the pack
of each layer, and the cloud account with no secret. Each rule is a jq program
over that document. A check that asks Palette or runs a tool adds its answer to
a copy of the document and then runs its program.

```mermaid
flowchart LR
  entity["the entity<br/>a file, or cluster:UID"]
  records["the records<br/>strata snapshot"]
  account["the cloud account<br/>no secret"]
  world[("the world")]
  static["static rules<br/>jq"]
  palette["palette rules<br/>POST .../validate, then jq"]
  cloud["cloud rules<br/>aws, gcloud, then jq"]
  watch["watch rules<br/>events, then jq"]
  report["the report<br/>terminal, markdown, JSON, HTML"]
  entity --> world
  records --> world
  account --> world
  world --> static --> report
  world --> palette --> report
  world --> cloud --> report
  world --> watch --> report
```

One document and one language mean one thing for a person to learn. A rule reads
as the `jq` line that shows the same fault by hand, and the report prints that
line. Strata ships the programs as data, so a company writes its own probes in
the same form, and a pipeline reads the list with `--rules --json`.

## The tiers

Each rule has a tier: where a check can find the fault.

| Tier | Runs where | Cost |
| --- | --- | --- |
| static | the entity and the records alone | milliseconds, no key |
| palette | one request to Palette, or one for each item of a list | seconds, a key |
| cloud | one command with the tool of the cloud | seconds, the tool and its credentials |
| watch | the conditions and the events of the cluster during the build | minutes, until the first stuck state |
| race | no check before the build finds it; the watch finds its effect | — |
| tool | a rule of the tool that makes the entity | out of scope |

Strata calls no cloud API itself. A cloud rule runs `aws` or `gcloud` when the
tool is on the machine, so the credentials stay where the person keeps them.
When the tool is not there, the rule is `NOT CHECKED`, with the command to run
by hand: the report names the check that did not run. A cloud rule can also read one list from
Palette before its command. That rule needs the key and the tool, and it is `NOT RUN` with no key.
Each call of a cloud is a fact of the list: see [The facts of the clouds](#the-facts-of-the-clouds).

## Each request one time in a run

A run sends each request one time. The backend keeps the answer of each request,
by its method, its path, and its body. A 4xx is an answer, and the backend keeps
it. A 401, a 403, and a 429 are errors of the key or of the rate, so they are not
answers.

A run changes no role of the key, so the backend keeps a 401 and a 403
as errors: the next rule gets the same error with no request. A 5xx is an
answer only for a check that names its code in
[`refusal_codes`](../reference/preflight-rules.md#a-refusal-at-a-5xx). An
error such as a 503 is not an answer, and the next rule asks again.

So `palette-validate`, `worker-cpu-floor`, `pack-dependency`, and
`ecr-oci-images` send the validate route one time. The six rules that read an
edge host send one request for each host. The world reads each profile of the
entity through the same backend, so `template-outside` sends no second request
for a profile. [The key of the live tier](../commands/preflight/tiers.md#the-key-of-the-live-tier)
shows a refusal of the key that stops three rules with one request.

## Two levels: probe and preflight check

Each rule has a level. The level says how much a person can trust the result.

- **Probe.** Strata knows the fault, and not yet all of how to find it, or the
  runs do not yet prove the check. The source or the documentation shows the
  fault, or a live run showed it once. A probe reports `PROBE PASS` or
  `PROBE FAIL` with its evidence, and does not change the exit code. `--strict`
  counts a failed probe as a failed check.
- **Preflight check.** Strata knows what to look for, where, and how, and the
  runs prove it. A failed preflight check makes the exit code `1`.

Each rule starts as a probe. A probe becomes a preflight check when each of
these is true:

1. A live run shows the fault.
2. The check is code, with a fixture that makes the fault and fails, and a
   fixture of a clean entity that passes.
3. The runs prove it, per engine that the rule names and per Palette release.
   A static rule is deterministic, so a run again adds nothing: one run that
   made the fault, and one clean run. A live or watch rule meets the bar of
   [Confidence](#confidence): the 95% lower bound of its catch rate and of its
   clean-pass rate is 80% or more.
4. The rule names the runs of its promotion as its evidence.

A preflight check that gives one wrong result, a failure of a clean build or a
miss of a fault, goes back to a probe, and the run is its evidence. A new
Palette release that changes the behavior does the same.

`strata preflight --promotion` compares the level of each rule with the ledger
and says `promote` or `demote`. With `--release`, it reads the runs of that release
alone: see [Confidence](#confidence). It reads the first rule too: a rule whose
status is `source` or `inferred` stays a probe whatever the runs of the plan
count, because the plan makes the fault in the entity and does not build; a
build that shows the fault makes the rule `seen`. A level that disagrees with the ledger is exit
`1`, so a rule cannot claim a level that the runs do not give. The level is a
field of the rule, changed by a person, with the run ids beside it.

## Confidence

A percentage of confidence is a count of runs, never an estimate. For each
rule, per engine and Palette release, the ledger holds the runs that made the
fault on purpose and the runs of a clean build, and what the check answered.

- **Catch rate:** of the runs that made the fault, the runs in which the check
  found it.
- **Clean-pass rate:** of the runs of a clean build, the runs in which the check
  passed.

Each rate shows its counts and the 95% lower bound of the rate (Clopper-Pearson,
one side), never the rate alone. With no wrong result in n runs, the bound is
0.05^(1/n):

| Correct runs | 95% lower bound |
| --- | --- |
| 3 of 3 | 37% |
| 5 of 5 | 55% |
| 10 of 10 | 74% |
| 14 of 14 | 81% |
| 20 of 20 | 86% |
| 30 of 30 | 90% |

One miss costs many runs: 13 of 14 is 70%, and 19 of 20 is 78%, both under the
bar. A rule with no runs shows `no runs`, and no percentage. The runs are of the
lab: one account, one region, one set of packs. They are not a sample of
another estate. The bar is `0.8`, as a field of each rule, so that it can go up.

A new Palette release sets the counts of a rule to zero for that release. A
release is its first two numbers, as strata reads a version: `4.10.3` and `4.10`
are one release, and so are `4` and `4.0`. A release that is not a version, such
as `dev`, is the same release only as the same text.

When a report names a release, only the runs of that release count. A run of an
older release counts for nothing. A run with no release also counts for nothing,
because the ledger does not say which release it proved. The report gives the
number of these older runs for each rule and engine.

A rule that no run proved on the release is a probe until a run proves it. So a
gate never depends on the behavior of an older release. `--promotion` with no
`--release` counts each run.

## The section scorecard

Each section of the catalog has one line of counts. It has no blended
percentage: a pool of the runs of different rules hides a bad rule. The
accuracy of a section is the lowest bound of its rules.

| Column | What it counts |
| --- | --- |
| rows | the rows of the section that apply to the engine |
| seen | the rows that a live run shows |
| with a check | the rows with a check in code |
| preflight | the rows promoted to preflight checks |
| runs | the rows with a run in the ledger on this engine |
| weakest bound | the lowest 95% lower bound among the rows with runs, or `no runs` when none has one |
| ran, passed, not run, not checked | the checks of this run |
| fail, probe fail, warn | the checks of this run that failed, in one class each: a counted failure, a probe that failed and does not count, and a warning. A warning is no failure. The summary line gives the same three counts |
| readiness | `passed / (ran + not run)`, or none when no check applies |

No number measures what the catalog does not hold. A low count of `seen` shows
where the runs are few: networking has the most rows and the least evidence, so
the lab runs go there first.

## Readiness, and the 80% gate

Readiness is the checks that passed over the checks that apply to the entity,
for the rules of severity `fail` and `warn`; a note is outside it. A check that
applies and did not run counts against it (`NOT RUN`: a tier not asked for, no
key, or `--no-exec`), because nothing shows that it passes: the static tier
alone over an aws entity is 4 of 19, not 100% of 4. A rule that does not apply
to the entity (`SKIP`: another release, a `when` that is not true, a watch rule
outside a watch) is outside the count. It is a view for a person and a gate for
a job: `--ready 80` is exit `1` under 80%. It says how ready an estate is to
start a first build, and where the work is first. It does not say that a build
will pass: a row that is `NOT CHECKED` (no check in strata-preflight) is
outside the count, and the report prints that count beside the readiness.

The readiness counts the checks of the tiers that ran. The static tier alone
and the three tiers give two numbers for one entity, so each form of the report
names the tiers beside the number: `readiness 20% (tiers static)`. Compare two
numbers of one set of tiers only.

## The facts of the clouds

A rule of the cloud tier runs the tool of a cloud and reads the answer. The rule depends on that
answer. A cloud changes: a service adds a field, renames one, or retires a value. Then the rule reads
nothing, and the tests of the catalog do not show it, because their fixtures are copies of the old
answers.

So [the list of the facts](../development/facts.md#the-facts-of-the-clouds) holds each call of a
cloud as a fact of the kind `cloud`. Each rule of the cloud tier is in one fact or more. A check
makes sure of that. The weekly contract run sends each call in the lab account. It compares the
shape of the answer with the answers in the fixtures of the rules.

### The calls of the clouds

Strata makes no call of a cloud itself. A rule runs the tool of the cloud, and the call is one of
these:

| Cloud | Service | What the rules read |
| --- | --- | --- |
| AWS | IAM | The policies of the account, the policies and the tags of a role, the instance profiles, and the simulation of a role |
| AWS | EC2 | The zones, the subnets, the route tables, the security groups, the images, the volumes, the VPCs, and the instances |
| AWS | EKS | The Kubernetes versions, and the versions of an add-on |
| AWS | CloudFormation | The status of the stack of the Cluster API provider |
| AWS | KMS | The state of a key |
| AWS | Service Quotas | The quota of vCPUs, the quota of nodes for each node group, and the quota of managed policies for a role |
| AWS | STS | The identity of the caller |
| GCP | Resource Manager and IAM | The IAM policy of the project, and its service accounts |
| GCP | Service Usage | The services that are on in the project |
| GCP | Compute Engine | The quotas of a region, the subnets of a network, and an image |
| GCP | Kubernetes Engine | The versions that a location offers, and the node pools of a cluster |
| Azure | ARM | The role assignments, the resource providers, and the use of vCPUs |

The lab has accounts of AWS and GCP. No run checks the calls of Azure, MAAS, or vSphere, and the fact
of each call gives the reason. Some rules have no call: they print the commands to run by hand. Their
facts give the reason too.

### The routes of Palette beside the calls

The scope of strata says: ask Palette first. A route of Palette that lists each field of a call
replaces the call, and the rule moves to the palette tier. A route that lists some fields gives them
to the rule. The call stays for the other fields, and its fact names the fields that the route lacks.

| Call | Route of Palette | Result |
| --- | --- | --- |
| `ec2 describe-subnets` | `GET /v1/clouds/aws/regions/{region}/vpcs` | `static-subnets` reads the route and is in the palette tier. The route lists each subnet with `subnetId` and `az`, in the VPC entry that holds it. `subnet-ips` stays in the cloud tier, because the route lists no count of free addresses. `lb-subnet-tags` stays, because it lists no tag. |
| `ec2 describe-security-groups` | `GET /v1/clouds/aws/securitygroups` | `sg-name-collision` reads the route and is in the palette tier. The route lists `groupId` and `groupName` for a VPC. |
| `ec2 describe-availability-zones` | `GET /v1/clouds/aws/regions/{region}/availabilityzones` | `eks-unsupported-zone` stays in the cloud tier. The route lists `name`, `state`, and `zoneId`. It lists no zone type, and the rule reads the zone type. |
| `ec2 describe-route-tables` | `GET /v1/clouds/aws/regions/{region}/vpcs` | `private-egress` and `eks-fargate-private` stay. The route lists `isPrivate` for a subnet, and no route. |
| `ec2 describe-vpcs` | `GET /v1/clouds/aws/regions/{region}/vpcs` | `teardown-order` stays. It reads the tag of the cluster, and the route lists no tag. |
| `service-quotas`, `compute regions describe`, `vm list-usage` | `GET /v1/clouds/{aws,gcp,azure}/regions/{region}/instancetypes` | `aws-quotas`, `gcp-quotas`, and `azure-vcpu-quota` read `cpu` of the route for the vCPUs of a pool. They stay in the cloud tier, because no route lists a quota. |
| `compute networks subnets list` | `GET /v1/clouds/gcp/projects/{project}/regions/{region}/networks` | `gke-secondary-ranges` stays. The route lists the `id` and the `name` of a subnet, and no address range. |
| `kms describe-key` | `GET /v1/clouds/aws/regions/{region}/kmskeys/validate` | `kms` stays. The route tells whether the ARN is in the list of keys, and it reads no state. See [The KMS key route](./palette/validate-routes.md#the-kms-key-route). |
| `ec2 describe-images` | `POST /v1/clouds/aws/regions/{region}/images` | `aws-ami` and `eks-launch-template` stay. The route takes the credentials of the account in its body, and finds an image by its name. `eks-launch-template` reads an image by id and its state. |
| `iam list-attached-role-policies` | `POST /v1/clouds/aws/policyArns/validate` | The policies on the nodes role. The route tells whether a policy ARN exists. |
| `services list` | `POST /v1/clouds/gcp/properties/validate` | The services that are on. The route reads the project and the zones. |

The three quota rules read the route and the tool in one check. The check asks Palette for the
instance types of the region, then runs the command for the quota, and compares the two. The route
lists the `cpu` of a type.

When the query says nothing, the route drops each type with fewer than 2 vCPUs or less than 4 GiB of
memory. The check sends `cpuGtEq=0&memoryGtEq=0`, so the route lists the small types too.
`instance-offering` sends the same query, so one request answers the four rules. A pool whose type
the route still does not list, such as an old family, fails the check. The check cannot count the
vCPUs of that pool.

A rule file has no shared jq definition, so each of the four rules writes the lookup. The lookup is
the two messages of a refusal, and the read of `cpu` for a pool. A test in
`crates/strata-preflight/tests/catalog.rs` fails when a fifth rule reads the route. Then add one section of jq
definitions to the catalog, and move the lookup into it.

The checks `instancetypes-cpu`, `instancetypes-default-filter`, `vpcs-route-keys`,
`zones-route-keys`, and `sgs-route-keys` of
[the live run of the plan](../development/live-runs.md#preflight-plansh) ask the routes, and
expect the keys of each answer. A new key can be a field that a cloud rule reads. Then that rule
can move to the palette tier.
[What no route checks](./palette/validate-routes.md#what-no-route-checks) says that no route runs a
quota, a policy, a permission, or a version check of a cloud.

### The tables of cloud facts

A rule does not hold a table of cloud facts, such as a list of zones, instance types, regions,
images, or limits. The table becomes wrong when the cloud changes. A rule reads the fact from the
cloud at the run, or from a route of Palette. When a rule must hold the table, a fact of the list
proves it. The fact has the date of the table, and a call whose answer must list each value.

The test of the list finds the tables. It reads the programs of the rules and the code of strata.
It looks for these texts:

- A zone id, a region, an instance type, or a machine type.
- An Azure size, an image id, an AMI type, or a quota code.

A text of that kind is in a fact, or the test fails. The code of strata holds none.

The rules hold these tables today:

| The table | How the contract run proves it |
| --- | --- |
| The zone ids that EKS takes no cluster subnet in | The list of the zones of each region shows each id. Each account sees its own zone ids. An id that the lab account lacks is a result that the account cannot check, and it is no difference. |
| The default limit of managed policies for a role | The default quota of Service Quotas gives the figure. The rule `iam-role-policy-quota` reads the quota of the account, and uses this default when it cannot. The test of the list finds the figure as a whole word in the program of the rule. |

A rule does not read a vCPU count from the name of a type. The three quota rules read `cpu` from
the instance type route of Palette. A list of the names that a build needs is no table of cloud
facts. Examples are the roles, the policies, the services, and the actions of the documentation of
Palette. The evidence of the rule names the page.

## The decisions

| # | Decision | Instead of | Consequence |
| --- | --- | --- | --- |
| P1 | Rules are data in YAML, with the check as a jq program. | Each check as Rust code. | A person reads a rule as the `jq` line that shows the fault by hand; the report prints that line. A company writes its own probes in the same form. A new rule needs no release of strata. |
| P2 | One world document for every kind of check. | A shape for each kind. | One thing to learn, one fixture format, one `world.json` of `--world` to reproduce from. |
| P3 | A 4xx of Palette is an answer, not an error. | Every non-2xx as `ERROR`. | The validate routes refuse a wrong entity with a 400 and a code: that is the result. A 5xx or a transport error stays `ERROR`, exit `2`, except a 5xx with a code that the check names in `refusal_codes`. |
| P4 | Strata runs the tool of the cloud, and calls no cloud API. | A cloud SDK in strata. | No credential passes through strata. The command in the report is the command a person runs. A tool that is not there is `NOT CHECKED`, named. |
| P5 | Two levels, and a failed probe does not change the exit code. | One level. | A young rule cannot stop a build by itself. `--strict` is the opt-in. |
| P6 | Confidence is a count of runs with a one-sided lower bound, per engine and release. | A percentage a person estimates. | The bound falls fast with one miss, so a promoted rule is one that the runs earned. A level that the ledger does not support fails `--promotion`. |
| P7 | The level is a field of the rule, and a check keeps it honest. | The level derived from the ledger at run time. | A person promotes with the run ids beside it, and the check refuses a level the runs do not give; a company promotes its own probes on its own runs. |
| P8 | `strata-preflight` is a package of its own, and `strata preflight` runs its binary. | A module of the strata crate. | The strata crate stays free of the jq engine. Another repository depends on the package by its git address. A release ships both binaries in one directory. |
| P9 | The catalog keeps every row of #91, with a check or without. | Rules for the checks that run. | A row with no check is `NOT CHECKED` with its reproduce lines: the row is in the report, not in a comment. |
| P10 | The `cluster:UID` form turns the cluster into the body of a create, with the variable values of its profiles. | Rules that read the cluster document. | One shape for a file and a cluster; a change file merges over it, pool by pool and variable by variable. The validate route reads the values, so a body with no values does not answer for this cluster. |

## Where preflight belongs

`strata preflight` follows the rule of
[Where each part belongs](../boundary.md#the-rule-that-decides). Palette has
validate routes, and the console calls them in its create wizard. A create
through the provider or the API goes to the create route, and the checks of the
cloud account, its quotas, and its network are outside the routes. Strata calls
the routes for you, reads the entity and the records, and runs the tool of the
cloud on your machine. It calls no cloud API and keeps no credential. A check
that belongs in Palette, such as a cluster status that names the refusal of the
cloud, is a row of the catalog with its owner, and a findings report proposes it
to Spectro Cloud.
