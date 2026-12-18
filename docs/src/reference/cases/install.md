# More cases of the install

[Install](../../install.md) gives the short way to install strata. This page gives the other
ways, the checks by hand, and the install in the reusable workflows.

## The files of a release

Each release has these files:

- Three binaries for each platform: `strata`, `strata-preflight`, and `strata-tui`.
- The CI scripts.
- The installer.
- A `SHA256SUMS` file over all of them.
- A Sigstore signature for each file.

[Install](../../install.md#one-command) gives the platforms.

## One file by hand

This downloads one binary of a release, checks it, and installs it:

```bash
v=v0.41.0; t=x86_64-unknown-linux-musl
url=https://github.com/como-technologies/strata/releases/download/$v
curl -fsSL -O "$url/strata-$t" -O "$url/SHA256SUMS"
sha256sum --check --ignore-missing SHA256SUMS   # macOS: shasum -a 256 --check --ignore-missing SHA256SUMS
chmod +x strata-$t && sudo mv strata-$t /usr/local/bin/strata
```

## Check an install

`install-strata.sh` gives the three binaries short names: `strata`,
`strata-preflight`, and `strata-tui`. `SHA256SUMS` names them by their release
names, such as `strata-x86_64-unknown-linux-musl`. So
`sha256sum --check --ignore-missing SHA256SUMS` does not find them in the
directory of an install. It passes, but it checks no binary.

This check gives the three lines of the target the short names. It has no
`--ignore-missing`, so a missing binary fails it. `$t` and `$url` are those of
[One file by hand](#one-file-by-hand). `$v` is the tag that the last note of
the installer names.

The check of the three binaries in the directory of the install:

```bash
dir=~/.local/bin   # the --dir of the install
curl -fsSL -O "$url/SHA256SUMS"
sed -nE "s#  (strata(-preflight|-tui)?)-$t\$#  $dir/\1#p" SHA256SUMS | sha256sum --check   # macOS: shasum -a 256 --check
```

The check prints one line for each binary, with `OK` at the end. A binary that
is not the file of the release, or that is missing, gives `FAILED`, and the
check exits `1`. To check the signature of the same `SHA256SUMS`, see [Check the
signature by hand](#check-the-signature-by-hand).

## Check the signature by hand

The release workflow signs each file of a release with its own identity. A
checksum shows that a file is the file that the release lists. The signature
shows that the release workflow of this repository, at that tag, made the list.
One signature of `SHA256SUMS` covers each file that the list names, because the
installer checks each file against the list.

[Check the signature](../../install.md#check-the-signature) gives the identity
and the issuer to expect. `$v` and `$url` are those of
[One file by hand](#one-file-by-hand).

To check by hand, download the list with its bundle:

```bash
curl -fsSL -O "$url/SHA256SUMS" -O "$url/SHA256SUMS.sigstore.json"
cosign verify-blob SHA256SUMS --bundle SHA256SUMS.sigstore.json \
  --certificate-identity https://github.com/como-technologies/strata/.github/workflows/release.yml@refs/tags/$v \
  --certificate-oidc-issuer https://token.actions.githubusercontent.com
```

Each file has a bundle of its own, `<file>.sigstore.json`, for a check of one
file.

## The reusable workflows

Seven reusable workflows of this repository install strata: `comment.yml`,
`merge-gate.yml`, `preflight.yml`, `promote-gate.yml`, `retire-gate.yml`,
`upstream.yml`, and `verify.yml`. Each one installs strata in the same three
steps:

1. It checks out this repository at the tag in `strata-version`, into `.strata`.
2. It installs `cosign` with the action `sigstore/cosign-installer`.
3. It runs `.strata/scripts/ci/install-strata.sh` with `--require-signature`
   and `--bin-only`.

The installer is the only code that checks a release. It makes sure that the
release workflow of this repository signed `SHA256SUMS` at that tag, with the
identity of [Check the signature](../../install.md#check-the-signature). Then it
checks each binary against the list. The binaries go to `.strata/bin`. Each
workflow gets `strata`, `strata-preflight`, and `strata-tui` there.

The job fails in each of these cases:

| Case | Why the job fails |
| --- | --- |
| The signature does not verify. | The release workflow of this repository did not make the list. |
| The release has no signature. | `--require-signature` makes a missing signature an error. |
| A binary does not match `SHA256SUMS`. | The file is not the file that the release lists. |

The workflow file and the installer come from the same tag, so one tag sets the
trust. Give that tag to the workflow and to `strata-version`. The installer of
v0.24.0 and before has no `--require-signature`, so with such a `strata-version`
the job stops with `unknown option`. An organization that limits the actions of
its repositories must allow `actions/checkout` and `sigstore/cosign-installer`.
`observer-propose.yml`, `observer-publish.yml`, and `preflight-comment.yml`
install no binary: each one runs one script from the tag.

A call must give each required input, but GitHub accepts an empty value. A call
can also give an empty value to an input with a default. So the first step of
each reusable workflow that takes `strata-version` checks its required inputs.
It also checks each input that names a label, a directory, a namespace, the
records, or a threshold:

| Workflow | The inputs that the first step checks |
| --- | --- |
| `comment.yml` | `a`, `b`, `label`, `threshold`, `strata-version` |
| `merge-gate.yml` | `records`, `rollback-label`, `strata-version` |
| `observer-propose.yml` | `dir`, `namespace`, `strata-version` |
| `observer-publish.yml` | `records`, `namespace`, `strata-version` |
| `preflight-comment.yml` | `strata-version` |
| `preflight.yml` | `source`, `out`, `strata-version` |
| `promote-gate.yml` | `records`, `strata-version` |
| `retire-gate.yml` | `version`, `strata-version` |
| `upstream.yml` | `records`, `label`, `strata-version` |
| `verify.yml` | `records`, `label`, `strata-version` |

When such an input is empty, or holds only spaces and new lines, the job stops
with exit `2` before its first checkout. The log and an annotation of the run
name the input and the form of its value, such as `releases/**/*.json`. The
message for an input with a default gives that default as its example. The
message for `strata-version` gives the tag of the release.
Without this check, an empty `strata-version` checks out the default branch of
this repository, and not a release. An empty label is the name of no label: see
[Pull request comments](../../automation/pr-comments.md#options).

`observer-propose.yml` and `observer-publish.yml` also need the secret
`kubeconfig`. A call can give it an empty value, for example when your
repository does not have the secret that the call names. After the check of the
inputs, the first step also checks the secret `kubeconfig`. When it is empty, or
holds only spaces and new lines, the job stops with exit `2` before its first
checkout. The message names the secret, and gives `OBSERVER_KUBECONFIG` of
[the observer](../../automation/observer.md#approve-the-records-with-a-pipeline) as
its example. Without this check, kubectl gets an empty kubeconfig, and its error
names no secret.

`strata-version` takes a tag, and not `latest`, because the workflow file comes
from the tag of the `uses` line. With `latest`, the first step stops the job
with exit `2`, and its message gives the tag of the release as an example. The
installer and the GitLab drop-in take `latest`.

## Install with Cargo

The package of strata on crates.io is `strata-palette`, and it gives the command `strata`:

```bash
cargo install --locked strata-palette
```

The package does not give `strata-preflight` or `strata-tui`. So
`strata preflight` and `strata tui` need the binaries of a release.

## Build from source

These recipes build the binaries in a checkout:

```bash
just build                                        # strata, strata-preflight, and strata-tui in target/release/
just build-target x86_64-unknown-linux-musl       # the same build as a release
```

`just build` runs `cargo build --release`. A Linux target builds in the
containers of `cross`. [Build and test](../../development/build-test.md) gives
each other recipe.
