# Install

One command installs `strata`, `strata-preflight`, and `strata-tui` from a release, with no
token. It checks each file before it installs it.

## Requirements

| Tool | Function |
| --- | --- |
| `strata` | The command line. One static binary. |
| `strata-preflight` | The preflight checks; `strata preflight` runs it from the same directory. One static binary, in every release from the one after v0.15.0. |
| `strata-tui` | The terminal UI; `strata tui` and `strata` on a terminal run it from the same directory. One static binary, in every release from v0.42.0. |
| A Palette API key | Reads the profiles and clusters. |
| `curl`, `jq` | Read the JSON documents in scripts and in this book, and fetch a release. |
| `gh` | Posts pull request comments and drift issues. |
| `cosign` 3 or later | Checks the signature of `SHA256SUMS`. Optional, unless you give `--require-signature`. |
| Rust, `just` | Install with Cargo, or build from source. `cross` builds another target. |

## One command

This installs the three binaries in `~/.local/bin`:

```bash
curl -fsSL https://github.com/como-technologies/strata/releases/latest/download/install-strata.sh \
  | bash -s -- --bin-only --dir ~/.local/bin
```

`install-strata.sh` is in every release, and does these steps:

```mermaid
flowchart TD
  release["Read the release"] --> target["Find the binary for this machine"]
  target --> cosign{"cosign 3 or later on the PATH?"}
  cosign -- yes --> signature["Check the signature of SHA256SUMS"]
  cosign -- no --> sums["Check each file against SHA256SUMS"]
  signature --> sums
  sums --> put["Put the three binaries in the directory, and the CI scripts without --bin-only"]
  put --> path["Print the path of the strata binary"]
```

| Option | Effect |
| --- | --- |
| `--version v0.42.0` | Installs that release. The default is `STRATA_VERSION`, else `latest`, the newest release. An empty version stops the install with exit `2` before any request. |
| `--repo OWNER/REPO` | The repository to read. The default is `STRATA_REPO`, else `como-technologies/strata`. |
| `--bin-only` | Installs the three binaries alone. The release after `v0.7.1` is the first one with this option. |
| `--dir DIR` | Where to install. The default is `.strata`. |
| `--target TARGET` | Overrides the target this machine detects. |
| `--require-signature` | Stops with exit `2` before any download when `cosign` 3 or later is not on the `PATH`. Also stops when the release has no signature. |

| Target | Platform |
| --- | --- |
| `x86_64-unknown-linux-musl` | Linux, x86-64. No shared libraries. |
| `aarch64-unknown-linux-musl` | Linux, ARM64. No shared libraries. |
| `x86_64-apple-darwin` | macOS, Intel |
| `aarch64-apple-darwin` | macOS, Apple silicon |

The installer needs no token. It reads the release from the API of GitHub. When
`STRATA_TOKEN`, `GITHUB_TOKEN`, or `GH_TOKEN` is set, it sends the first of them.
GitHub limits the requests that have no token for each address, and the runners
of a pipeline can share one. So give a token in a pipeline. A private fork in
`--repo` also needs a token.

## Check the signature

The installer checks the signature of `SHA256SUMS` when `cosign` 3 or later is on the `PATH`:

| `cosign` | What the installer does |
| --- | --- |
| 3 or later, and the signature verifies | It prints `signature verified` and continues. |
| 3 or later, and the signature does not verify | It stops with exit `2` and installs nothing. |
| None | It installs, and prints that it did not check the signature. |
| Older than 3 | It installs, and prints `signature not verified: cosign older than 3`. The bundles of a release are in the format of `cosign` 3. |

Give `--require-signature` to stop in the last two cases. The identity to expect
is the release workflow at the tag of the release, and the issuer is the OIDC
service of GitHub Actions:

| Field | Value |
| --- | --- |
| Identity | `https://github.com/como-technologies/strata/.github/workflows/release.yml@refs/tags/<tag>` |
| Issuer | `https://token.actions.githubusercontent.com` |

## The reusable workflows

The reusable workflows of this repository install strata with this installer and
`--require-signature`. [The reusable workflows](./reference/cases/install.md#the-reusable-workflows)
gives their steps, the inputs that their first step checks, and each case that
stops a job.

## Other ways

[More cases of the install](./reference/cases/install.md) gives these:

- [One file by hand](./reference/cases/install.md#one-file-by-hand)
- [Check an install](./reference/cases/install.md#check-an-install)
- [Check the signature by hand](./reference/cases/install.md#check-the-signature-by-hand)
- [Install with Cargo](./reference/cases/install.md#install-with-cargo)
- [Build from source](./reference/cases/install.md#build-from-source)

Next: [Configure](./configure.md).
