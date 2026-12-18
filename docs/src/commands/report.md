# strata report

Print the values that Palette gave and that this release of strata does not know. `strata report`
reads the log of such values on your machine, and it sends nothing. See
[What strata can report](../reference/report.md).

## The report

Here two runs of `strata list profiles --detail` noted a type of the profile `aws-stack@1.1.12` that this release does not know:

```text
{{#include ../output/unknown-value-report.txt}}
```

## The report as markdown and as JSON

`--format markdown` prints the report as the body of an issue:

```text
{{#include ../output/unknown-value-report-markdown.txt}}
```

`--json` prints [`strata-report/1`](../reference/documents.md#strata-report1), with the fields of the log and a `count` in each entry:

```text
{{#include ../output/unknown-value-report-json.txt}}
```

## A link that opens a new issue

`--link` prints the address of a new issue of strata, as one long line:

```text
{{#include ../output/unknown-value-report-link.txt}}
```

## The lines that you sent

`--sent` prints the report and then marks its lines as sent, so the next report holds only the new lines:

```text
{{#include ../output/unknown-value-report-sent.txt}}
```

## What to expect

| Result | Meaning |
| --- | --- |
| Exit `0` | Strata printed the report, or a link. A report with no value is also exit `0`. |
| Exit `2` | The log has a [line that is not valid](../reference/cases/report.md#a-line-that-is-not-valid), the link is too long, strata knows no state folder, or strata cannot read a file. |
| Standard error | It stays empty. The [hint](../reference/report.md#the-hint) belongs to the note of an unknown value, and this command writes no note. |

## Options

The help of the command:

```text
{{#include ../output/help-report.txt}}
```

| Option | What it does |
| --- | --- |
| `--link` | It takes no `--format` and no `--json`. |
| `--all` | The report holds each line of the log again, also the lines that you marked. |
| `--json` | `strata schema report` prints its JSON Schema. |
| `--format`, `--compact`, `--color`, `--no-color`, `-q` (`--quiet`) | See [Output formats](./index.md#output-formats). `--quiet` changes nothing for this command, because it writes no progress note. |
