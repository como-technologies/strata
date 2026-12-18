<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/logo/strata-lockup-horizontal-dark.svg">
  <img src="assets/logo/strata-lockup-horizontal-light.svg" alt="strata" height="64">
</picture>

# strata

[![version](https://img.shields.io/badge/version-0.42.0-blue)](Cargo.toml)
[![the book](https://github.com/como-technologies/strata/actions/workflows/ci.yml/badge.svg)](https://como-technologies.github.io/strata/)

Record, compare, and check what Spectro Cloud Palette holds: cluster profile
versions, the clusters, edge hosts, cluster groups, and app profiles that run
them, and pack versions in a registry. A published profile version is what
Palette builds a cluster from. Strata calls it a release.

Palette names a version by its name and its number, and a published version can
be updated after its publish. Strata adds a digest of the content of a version,
the root, and keeps it in a record in your repository. Equal roots mean one
release. When the roots differ, strata names the layer, the value, and the
impact on running clusters. A record in Git holds the content that the team
approved, and a check against Palette shows each change after the approval.
[The everyday loop](docs/src/loop.md) says when to use strata, and how to start.

## Quick start

```bash
export PALETTE_API_KEY=...        # or put it in ~/.palette.env
export PALETTE_PROJECT=dev

strata list                                                     # the refs in the project
strata snapshot aws-stack@1.1.1 -o aws-stack.json               # record a release
strata verify aws-stack.json                                    # exit 1 when somebody changed it
strata compare aws-stack.json cluster:payments                  # does the cluster run it?
strata compare aws-stack@1.1.0 aws-stack@1.1.1                  # what changed, and the impact
strata compare pack:csi-aws-ebs@1.63.1 pack:csi-aws-ebs@1.65.0  # two pack versions
strata preflight cluster.json --cloud eks                       # can Palette build this cluster?
```

With no tenant, `just examples` builds real profiles offline. See the
[quick start](docs/src/quickstart.md).

## Commands

| Task | Commands |
| --- | --- |
| Find | `list`, `packs` |
| Record | `snapshot`, `candidate` |
| Compare | `compare`, `same-release` |
| Check | `verify`, `consumers`, `behind` |
| Before a build | `preflight` |
| What strata does not know | `report` |
| Reference | `schema` |
| See the answers in a terminal UI | `strata` with no arguments, or `tui` |

Run `strata --help` for the list, and `strata <command> --help` for the options.

## Install

```bash
curl -fsSL https://github.com/como-technologies/strata/releases/latest/download/install-strata.sh \
  | bash -s -- --bin-only --dir ~/.local/bin
```

[Install](docs/src/install.md) gives the options, the other platforms, the
signature check, the install with Cargo, and the source build.

## Documentation

The book is at <https://como-technologies.github.io/strata/>.

```bash
just docs-serve   # build the book and open it at http://localhost:3000
```

| Page | For |
| --- | --- |
| [Quick start](docs/src/quickstart.md) | the first commands |
| [The everyday loop](docs/src/loop.md) | when to use strata, how to start from nothing, and a normal day |
| [Use cases](docs/src/use-cases/index.md) | a problem, the commands, the output, and the fix |
| [Commands](docs/src/commands/index.md) | each command, its output, and its options |
| [Automation](docs/src/automation/scripts.md) | scripts, pull request comments, drift issues, the library |
| [The observer](docs/src/automation/observer.md) | a service that shows the checks on a page in one cluster |

The source is in `docs/src/`.

## Requirements

To use strata: the three binaries, `strata`, `strata-preflight`, and `strata-tui`, a Palette API key, `jq`, and `gh`.
[Install](docs/src/install.md) lists each.

To work on strata:
[Build and test](docs/src/development/build-test.md) and
[Write the documentation](docs/src/development/documentation.md) list the tools
and how to install them.

## Development

```bash
just lint && just test   # before a commit
just docs-check          # the output in the book is the output of this build
```

[Where to look](docs/src/development/repository.md) gives each folder and the place of each task.
[Build and test](docs/src/development/build-test.md) and
[Write the documentation](docs/src/development/documentation.md) give the rules.
[CONTRIBUTING](CONTRIBUTING.md) gives the steps for a pull request,
[CODE_OF_CONDUCT](CODE_OF_CONDUCT.md) gives the conduct this project keeps, and
[SECURITY](SECURITY.md) says how to report a vulnerability.

## License

Apache License 2.0. See [LICENSE](LICENSE).
