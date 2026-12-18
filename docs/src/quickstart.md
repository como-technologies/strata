# Quick start

Six steps record a release, check it, and compare it. They use the project `dev` of this book,
where the cluster `payments` runs `aws-stack@1.1.0` and three add-on profiles. With your own
tenant, use your names.

<div class="playground-demo">

`just playground quickstart` serves this project on this machine, with no key and no cost.

</div>

```mermaid
flowchart LR
  refs["Find the refs"] --> record["Record a release"]
  record --> verify["Palette still has it"]
  verify --> cluster["A cluster runs it"]
  cluster --> versions["Compare the next version"]
  versions --> repave["Ask Palette: does the move repave?"]
```

## 1. Find the refs

Set the project, and list what it holds: the first column is a [ref](./reference/refs.md).

```bash
export PALETTE_PROJECT=dev
```

```text
{{#include output/quickstart-list.txt}}
```

## 2. Record a release

Keep the file in a repository: its root `8a8a64d3f95d` identifies the release.

```text
{{#include output/quickstart-snapshot.txt}}
```

## 3. Make sure that Palette still has it

`OK` and exit `0`: the published version did not change.

```text
{{#include output/quickstart-verify.txt}}
```

## 4. Make sure that a cluster runs it

`IDENTICAL`: the cluster runs the [recorded release](./commands/compare/clusters.md#compare-a-profile-version-with-a-cluster).

```text
{{#include output/quickstart-cluster.txt}}
```

## 5. Compare the next version

The [`note` line](./commands/compare/versions.md#the-checks-of-a-move) names a required variable
that the move adds.

```text
{{#include output/quickstart-versions.txt}}
```

## 6. Ask Palette if the move repaves

The last line gives the [answer of Palette](./commands/compare/repave.md): no repave, as the `in-place` impact of step 5 says.

```text
{{#include output/quickstart-repave.txt}}
```

## Without a tenant

With Rust and `just`, a checkout builds three versions of `aws-stack` [offline](./development/examples.md), and compares two:

```bash
just examples
```

```text
{{#include output/quickstart-offline.txt}}
```

## Next

- [The everyday loop](./loop.md): when to use strata.
- [A published version is edited in place](./use-cases/edited-in-place.md): step 3 on a schedule.
- [The observer](./automation/observer.md): the same checks on a timer.
- [Palette gives a value that strata does not know](./use-cases/unknown-value.md): a note of an
  unknown value.
