# Commands

`strata --help` lists every command, and `strata <command> --help` gives the
options of one:

```text
{{#include ../output/help.txt}}
```

## The commands in a release cycle

[The jobs of the loop](../automation/jobs.md#the-jobs-and-their-commands) says who runs each command, and when.

```mermaid
flowchart LR
  subgraph Find
    list
    packs
  end
  subgraph Record
    snapshot
    candidate
  end
  subgraph Compare
    compare
    same-release
  end
  subgraph Check
    verify
    consumers
    behind
    preflight
  end
  list --> snapshot --> compare --> verify
  candidate --> snapshot
  snapshot --> same-release
  verify --> consumers
  snapshot --> behind
```

| Step | Pages |
| --- | --- |
| Find | [list](./list.md), [packs](./packs.md) |
| Record | [snapshot](./snapshot.md), [candidate](./candidate.md) |
| Compare | [compare](./compare.md), [same-release](./same-release.md) |
| Check | [verify](./verify.md), [consumers](./consumers.md), [behind](./behind.md), [preflight](./preflight.md) |
| What strata does not know | [report](./report.md) |
| The JSON Schema of a document | [schema](./schema.md) |
| The answers for your records in a terminal UI | [tui](./tui.md) |

## Refs

A ref names what a command reads. [Refs](../reference/refs.md) gives each form.

| Ref | Example |
| --- | --- |
| A name and a version | `aws-stack@1.1.1` |
| The highest version of a name that is not a pre-release | `aws-stack@latest` |
| All profiles that a cluster runs | `cluster:payments` |
| A snapshot file | `releases/1.1.1/dev.json` |

## Exit status

Exit `0` and `1` give the answer of a command, and `2` says that strata could not answer.
[Branch on the exit status](../automation/scripts.md#branch-on-the-exit-status)
gives the exit status of each command.

## Output formats

`compare`, `same-release`, `verify`, `consumers`, `behind`, `list`, `packs`, and
`report` take the same options:

| Option | Output |
| --- | --- |
| `--format terminal` | The default. Text, with color on a terminal. |
| `--format markdown` | Tables for a pull request comment or an issue. |
| `--format json`, `--json` | A JSON document for a script. |
| `--compact` | The JSON on one line. |
| `--color auto\|always\|never`, `--no-color` | Color of the terminal text, and of the messages on standard error. See [The look of each line](../reference/formats.md#the-look-of-each-line). |
| `-q`, `--quiet` | No progress messages on standard error, no note of an unknown value, and no warning of the send. |

[Report formats](../reference/formats.md) and
[JSON documents](../reference/documents.md) describe each output.
