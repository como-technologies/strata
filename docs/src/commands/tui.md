# strata tui

`strata tui` opens a terminal UI on your records, as `k9s` does for
Kubernetes. Each screen shows the answers of the commands of strata, and you
move between the screens with keys. The UI reads Palette as the commands do,
and it writes nothing to Palette.

`strata` with no arguments opens the same UI when standard input and standard
output are terminals. With no terminal, `strata` prints the usage and exits
`2`, as before, so a script sees no change. `strata tui` runs the `strata-tui`
binary beside `strata`, as `strata preflight` runs `strata-preflight`.

```bash
strata                                 # the UI, on a terminal
strata tui --records 'runs/*.json'     # the UI on the records of another glob
strata tui --print :records            # one screen, with no UI
```

The examples use the project `dev`, with four records of `aws-stack`. After the
records, a bump took the uid of 1.0.0, 1.1.0 got another name, and a person
edited 1.1.1 in place. The record of 1.1.0 in `prod` did not change.

<div class="playground-demo">

`just playground tui` opens the UI on this tenant on this machine, with no key and no cost.

</div>

## The screen `:records`

`:records` shows one row for each record of the glob, with the answer of
`verify`:

```text
{{#include ../output/tui-records.txt}}
```

`FINDING` names the kind of each drift, as the observer names it:
`published-changed`, `overwritten`, `renamed`, or `gone`. [The
findings](../development/observer.md#the-findings) gives the rule of each kind.
A row that strata could not check shows the error code of Palette in its place.

Enter opens the detail of a row. It shows four parts:

| Part | Command |
| --- | --- |
| The findings | `strata verify RECORD` |
| Who changed the version | `strata verify RECORD --who` |
| The newer versions | `strata behind RECORD` |
| The records that are one release with it | `strata same-release RECORD OTHER`, for each other record of the glob |

## The frame and the keys

The header names the tenant, the project, and the glob of the records. It also
says what the reads show about the key: `each read works`, or the permission
that Palette refused, with its error code. The status line shows the last
message, or the keys.

| Key | What it does |
| --- | --- |
| `:` | Opens a screen, such as `:records`. |
| `/` | Keeps the rows that hold a text. |
| `Enter` | Opens the row. |
| `Esc` | Goes back, or clears the filter. |
| `Space` | Marks the row, or clears its mark. |
| `?` | Shows each key. |
| `r` | Reads the screen again from Palette. |
| `j, Down` | Goes to the next row. |
| `k, Up` | Goes to the row before. |
| `q, Ctrl-C` | Quits. |

## The reads

A read of Palette runs off the thread of the UI. The row shows `reading` until
the answer comes, and the keys work while the read runs. The UI keeps each
answer, so a move back and forth reads Palette one time. `r` reads it again.

A read that fails shows the error code of Palette on the row and on the status
line, such as `HTTP 403: AccessDenied`. The screen stays. The UI gives the
terminal back when it ends, also after a panic.

## Each screen holds the documents of its commands

A screen holds the document that `--json` of each of its commands prints, and
draws that document. So the UI and the commands always agree.

`--print :records --json` writes each document of the screen and of its rows,
with the arguments of its command:

```text
{{#include ../output/tui-documents.txt}}
```

`strata` with the same arguments prints the same document, apart from the times
of the run.

## What to expect

| Exit | Meaning |
| --- | --- |
| `0` | The UI ended with `q`. With `--print`, each read worked. |
| `2` | A read of `--print` failed, and standard error names it. Or the UI has no terminal, and the command has no `--print`. |

`strata` with no arguments on a terminal, and no `strata-tui` beside it, prints
the usage and one line that says how to install it. Then it exits `2`. See
[Install](../install.md).

## Options

```text
{{#include ../output/help-tui.txt}}
```

`--records` takes the glob of the record files, in quotes. `--project` and
`--project-name` give the project of each read, as they do for `strata verify`.
An empty `--project` is tenant scope.

`--print` writes one screen to standard output with no UI, and exits.
`--json` with `--print` writes the document of each command of the screen and of
its rows. The book, the tests, and the live example read a screen so.

`-h` (`--help`) prints the help, and `-V` (`--version`) prints the version.
