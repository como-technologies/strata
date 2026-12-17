# The rules and the custom probes

The catalog that a check runs, and a file of probes of your own.
[strata preflight](../preflight.md) gives the exit codes and the options.

## The rules

`--rules` lists each rule that applies to an engine, with its tier, its level, its severity, its status, and its engines:

```text
{{#include ../../output/preflight-rules.txt}}
```

| Option | What it does |
| --- | --- |
| `--rules --json` | The same list as a document, with the check of each rule. |
| `--rule ID` | Runs only the rule with that id. An id that is not in the catalog is a `usage` error with exit `2`: see [More cases](../../reference/cases/preflight.md#the-rules-and-the-custom-probes). |

## Custom probes

`--probes FILE` adds the rules of a file in
[the same format](../../reference/preflight-rules.md): the allowed regions, the
subnets of a landing zone, the tags that a policy needs, the cloud account of
each environment. A custom probe reads the same world document, runs the same
way, and follows the same promotion. Strata ships no custom probe and assumes
no topology.
[Custom probes of a company](../../automation/preflight.md#custom-probes-of-a-company)
shows a file.
