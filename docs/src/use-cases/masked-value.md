# A secret changes in a pack value

## The problem

The schema of a pack can give a value the format `password`. Palette then
serves `********` in place of that value: see
[Secrets in the values](../internals/palette/profiles.md#secrets-in-the-values).
A record holds the mask, and not the secret. So the root covers the mask, and
a change of the secret does not move the root.

In this example, `dev` and `prod` each have `aws-stack@1.1.10`. Its
`cert-manager` pack has the value `registryPassword`, and the schema of the pack
gives it the format `password`. The secret of `prod` is not the secret of
`dev`. Palette serves the same mask in the two projects.

**Who runs this.** A person who promotes a release, and the scheduled verify
job. The job is [Drift issues](../automation/drift-issues.md).

<div class="playground-demo">

`just playground masked-value` serves this tenant on this
machine, with no key and no cost.

</div>

## 1. The record holds the mask

```text
{{#include ../output/masked-record.txt}}
{{#include ../output/masked-values.txt}}
```

The values of the pack hold `********`. The record holds no list of the masked
paths: the values give them. `same-release`, `compare`, and `verify` find each
path in the values, and in the content of each manifest.

## 2. same-release passes the pair, and names the pack

```text
{{#include ../output/masked-same-release.txt}}
```

The two records have one root, so the pair is `IDENTICAL`, and `same-release`
exits `0`. The line under the pair tells you that the root does not show the
secret. The mask is what Palette serves, so the line does not stop the pair.
The JSON report gives the same fact in `pairs[].masked`:

```text
{{#include ../output/masked-same-release-json.txt}}
```

## 3. compare and verify name the pack

```text
{{#include ../output/masked-compare.txt}}
```

`compare` gives one `note` for each pack with a masked value. `verify` gives
the same note, and a line under the pack:

```text
{{#include ../output/masked-verify.txt}}
```

The verdict is `OK`: Palette serves the content of the record. A change of the
secret in Palette does not change this verdict.

## What to do

- Do not use a record to check a secret. Check the secret where you keep it,
  for example in a secret store with its own version history.
- Keep the secret out of the pack values. Give the pack the name of a
  Kubernetes Secret, and give each new secret a new name. Then a change of the
  secret is a change of the name, and the root shows it.
- Read the masked paths that `compare` gives before you keep a record in a
  repository. A masked value holds no secret, but each other value of the pack
  is in clear.

## Palette behavior

Palette masks a value of the format `password` when it serves the published
packs of a profile. It does not mask an empty value, or a value that holds a
variable. Strata writes the same mask itself, over the packs of a published
version, of a draft, of a cluster, and of a candidate. See
[Secrets in the values](../internals/palette/profiles.md#secrets-in-the-values).

Strata also masks each value whose key names a password, also with no schema:
see
[A key that names a password](../internals/palette/profiles.md#a-key-that-names-a-password).
It masks the console address of a pack of virtual machines too: see
[The console address of a pack of virtual machines](../internals/palette/profiles.md#the-console-address-of-a-pack-of-virtual-machines).
It masks each value of a Secret in the content of a manifest, and the digest of
that manifest. A new value of such a Secret is then no change of the manifest.
`same-release`, `compare`, and `verify` name its path under the manifest, such
as `manifests[name=db].stringData.token`: see
[A Secret in the content of a manifest](../internals/palette/profiles.md#a-secret-in-the-content-of-a-manifest).
The rule for each hash is at
[What the root does not cover](../internals/hashes.md#what-the-root-does-not-cover).
