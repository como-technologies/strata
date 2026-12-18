# The static tier and the live tier

The checks of the body of a create, or of a cluster as Palette holds it now:
first without a key, then with the answers of Palette.
[strata preflight](../preflight.md) gives the exit codes and the options, and
[More cases](../../reference/cases/preflight.md#the-static-tier-and-the-live-tier)
gives the other cases.

## The static tier: no key, no network

The static tier reads the body of the create and the records alone:

```text
{{#include ../../output/preflight-static.txt}}
```

| In the output | What it says |
| --- | --- |
| The first line | The tiers that ran. `offline` follows them when the run read nothing from Palette, as with `--offline`. |
| A line of a rule | The result, the id, what the rule checks, and the time. A failed rule adds its messages, a `reproduce:` line, and the fix for good with its owner. |
| `PROBE PASS`, `PROBE FAIL` | A [probe](../../internals/preflight.md#two-levels-probe-and-preflight-check). A failed probe does not change the exit code. |
| `PASS`, `FAIL` | A preflight check: a failed one makes the exit code `1`. |
| `NOT CHECKED` | A rule that strata cannot run here, with the commands to run by hand. |
| The last line | `NOT COUNTED` when no counted check ran, as here. It names the engine, and the exit is `0`. |

## The live tier: the answers of Palette

With a key, strata calls the [validate routes](../../internals/palette/validate-routes.md), and here the workers have too few cores for the packs:

```text
{{#include ../../output/preflight-live.txt}}
```

### The key of the live tier

Here the role of the key does not give [`cluster.create`](../../internals/palette/clusters.md#the-role-that-a-key-needs), so Palette refuses the validate route that three rules send with HTTP 403:

```text
{{#include ../../output/preflight-denied.txt}}
```

| Part | What happens |
| --- | --- |
| The request | Strata sends it one time, because the refusal stays for the run. |
| The report | It shows the error once, under `Requests that failed`, with the rules that it stopped. The error names the permission that the role does not give. An earlier answer to the key proved it, so the error does not name the key. |
| The rules | Each of these rules gives `ERROR`, and the exit is `2`. |
| The fix | Give the key a role with `cluster.create`, such as Cluster Admin. Or give `--tier static` to the job of a read-only key. |

## A cluster as Palette holds it

`strata preflight cluster:UID` makes the body of a create from the cluster, and `--out` with `--world` writes it to `entity.json`:

```text
{{#include ../../output/preflight-cluster-variables.txt}}
```

| Part | What it does with the variables |
| --- | --- |
| Each profile of the body | It holds the `name` of each variable and the `value` that the cluster gives it. |
| The validate route | It reads these values. So `palette-validate` and `worker-cpu-floor` answer for the values of the cluster, and not for the default values of the profile. See [The variables of the body](../../internals/palette/validate-routes.md#the-variables-of-the-body). |
| A rule over `.entity.spec.profiles[].variables` | It reads them too. |
| A sensitive variable | Strata sends its value as the mask that Palette gives, so the validate route gets a mask and not the secret. |
| A change file | It merges over the variables by name. A variable of the file replaces the value of the variable with that name. A new name adds a variable. |

## A rule over a list

Here a cluster template links the second profile of the entity, and the report names that profile and lists both requests:

```text
{{#include ../../output/preflight-each.txt}}
```

| Rule | It sends one request for each |
| --- | --- |
| `template-outside` | profile of the entity, because the create refuses a profile that a cluster template links |
| The edge host rules | host of each pool |

## A rule over the list of an account

Here `instance-offering` fails, because the list of the region marks a zone of the pools for `t3.xlarge`:

```text
{{#include ../../output/preflight-offering.txt}}
```

Palette lists some facts of a cloud account in one request. Examples are the
instance types of a region, its key pairs, its VPCs with their subnets, and the
security groups of a VPC. The tool of the cloud gives the same answer, but it
needs the credentials of the cloud on your machine. These rules need the key of
Palette alone. See
[The list routes](../../internals/palette/validate-routes.md#the-list-routes)
for what each route gives.

The `reproduce:` line of each rule asks the cloud, because the list is the
catalog of Palette and not the cloud. [More cases](../../reference/cases/preflight.md#a-rule-over-the-list-of-an-account)
shows `ssh-key-pair`, `static-subnets`, `sg-name-collision`, and the rules of a
quota.
