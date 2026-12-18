# strata tui

`strata tui` opens a terminal UI on your records, as `k9s` does for Kubernetes.
Each screen shows the answers of the commands of strata, and keys move between
the screens. The UI writes nothing to Palette, and
[asks Palette a question](#the-reads-and-the-questions) only on a key or in a
view that names the question.

<div class="playground-demo">

`just playground tui` opens the UI on the tenant of this page on this machine, with no key and no cost.

</div>

## Open the UI

`strata` alone opens the UI on a terminal, and `strata tui` takes the options:

```bash
strata                                 # the UI, on a terminal
strata tui --records 'runs/*.json'     # the UI on the records of another glob
strata tui --print :records            # one screen, with no UI
```

| Case | What `strata` does |
| --- | --- |
| `strata`, on a terminal | It runs the `strata-tui` beside it, with no argument. Standard input and standard output must both be terminals. |
| `strata`, with no terminal | It prints the usage and exits `2`, as before the UI. So a script or a pipeline sees no change. |
| `strata` on a terminal, and no `strata-tui` | It prints the usage and one line that says how to install the UI, and exits `2`. See [Install](../install.md). |
| `strata tui ...` | It runs `strata-tui` with the same arguments, as `strata preflight` runs `strata-preflight`. |

## The screen `:records`

After the records of this tenant, a bump took the uid of 1.0.0, 1.1.0 got another name, and a person edited 1.1.1 in place:

```text
{{#include ../output/tui-records.txt}}
```

| Column | What it shows |
| --- | --- |
| `RECORD` | One row for each record file of the glob. |
| `STATUS` | The answer of `verify`, or `reading` while the read runs. |
| `FINDING` | The kind of a drift, as the observer names it: `published-changed`, `overwritten`, `renamed`, or `gone`. [The findings](../development/observer.md#the-findings) gives the rule. A row that strata could not check shows the error code of Palette. |

| Part of a row that Enter opens | Command |
| --- | --- |
| The findings | `strata verify RECORD` |
| Who changed the version | `strata verify RECORD --who` |
| The packs, with their newer versions | `strata behind RECORD --no-impact` |
| The answer of Palette about the move of a pack line, after `a` | `strata behind RECORD --pin LAYER/NAME` |
| The records that are one release with it | `strata same-release RECORD OTHER`, for each other record of the glob |

## The screen `:profiles`

`:profiles` shows each profile version in the scope of the session, as `strata list profiles --detail` lists it:

```text
{{#include ../output/tui-profiles.txt}}
```

| Column | What it shows |
| --- | --- |
| `PROFILE` | One row for each profile version in the scope. |
| `SCOPE` and `TYPE` | The scope of the version, and its profile type. |
| `CONSUMERS` | The count of the consumer list of Palette: its clusters and its cluster templates. The row that Enter opens can name more, such as an edge host. |
| `NOTE` | `draft` for a version that nobody published. A version that strata could not read shows the error code of Palette. |

| Part of a row that Enter opens | Command |
| --- | --- |
| The packs, with the registry of each pack | `strata list profiles --detail` |
| The newer versions | `strata behind GLOB --no-impact`, one read for all the rows. A version that no record of the glob holds has no answer, and the row gives the command that records it. |
| The impact of the move to the newest version | `strata behind GLOB`, only after the key `a`. The status line names the question. |
| The clusters, the edge hosts, and the cluster templates that use the version | `strata consumers UID`. `list` lists no app profile, so no row names an app deployment. |

`--print :profiles --json` writes the document of `list`, then the document of `behind`, then one document of `consumers` for each row:

```text
{{#include ../output/tui-profile-documents.txt}}
```

## The screen `:clusters`

Here `payments` waits for the edit of its version 1.1.1, and the record of 1.1.1 is a newer version for `search`:

```text
{{#include ../output/tui-clusters.txt}}
```

| Column | What it shows |
| --- | --- |
| `REF` | One row for each cluster of the scope, as `strata list clusters` gives it. Then one row for each saved tag filter of the tenant, as `filter:NAME`. |
| `PROJECT` | The project of the cluster. |
| `UPDATE` | `an update waits` when Palette says so in `strata list clusters --detail`, or `reading` while the read runs. |
| `PROFILES OR LABELS` | The profile versions that the cluster runs, or the labels that the filter selects. A cluster that strata could not read shows the error code of Palette. |

| Part of a row that Enter opens | Command |
| --- | --- |
| The profile versions that the cluster runs | `strata list clusters --detail` |
| The update that waits | `strata compare cluster:NAME cluster:NAME@pending` |
| Each record of the glob that names the cluster | `strata compare RECORD cluster:NAME`. A glob with no record gives the command that records the cluster. |
| The answer of Palette about a move to a newer version | `strata compare RECORD cluster:NAME --repave`, only after the key `R`. The status line names the question. |
| The clusters that a saved tag filter selects | `strata list clusters --filter NAME` |

| Rule | What it says |
| --- | --- |
| A record that names a cluster | A record of the cluster, or a record of a version of a profile that the cluster runs. The version is in the project of the cluster, or each project can use it. |
| A move to a newer version | The compare of the record and the cluster gives `versionMove` `back`: the version of the record is above the version on the cluster. `R` asks only about a move that `compare --repave` takes. |
| What `--repave` sends | One question to the validate route of the cluster, and the cluster keeps its nodes: see [Ask Palette if the change repaves](compare/repave.md). |
| A cluster of another project | At tenant scope, the ref of the cluster names its project: `project:UID/cluster:NAME`. |

`--print :clusters --json` writes the documents of the screen, of each cluster, and of the saved tag filter:

```text
{{#include ../output/tui-cluster-documents.txt}}
```

## The screen `:registries`

`:registries` gives one row for each registry in the scope:

```text
{{#include ../output/tui-registries.txt}}
```

| Part | What it shows |
| --- | --- |
| A row | One registry in the scope, as `strata list registries` gives it. |
| Enter on a row | The screen `:packs`, with the packs of the registry that the records and the profile versions of the scope name. |

## The screen `:packs`

`:packs` lists the packs that the records and the profile versions of the scope name, and no other pack:

```text
{{#include ../output/tui-packs.txt}}
```

`:packs cert-manager` lists the versions that the registry offers for one pack:

```text
{{#include ../output/tui-pack.txt}}
```

`:packs cert-manager 1.21.1`, or Enter on that version, shows where the version runs:

```text
{{#include ../output/tui-pack-runs.txt}}
```

`:packs cert-manager 1.21.0 1.21.1`, or Space on the two versions and `d`, shows their diff:

```text
{{#include ../output/tui-pack-diff.txt}}
```

| Part of the screen | Command |
| --- | --- |
| The packs that the scope names | `strata list profiles --detail` and `strata behind GLOB --no-impact` |
| The versions of a pack | `strata packs NAME` |
| Where a version runs, and the column `RUNS` | `strata consumers pack:REGISTRY/NAME@VERSION` |
| The diff of two marked versions | `strata compare pack:NAME@A pack:NAME@B` |

| How to open it | What it shows |
| --- | --- |
| `:packs` | The packs that the records and the profile versions of the scope name. A pack that no registry offers, such as a manifest pack, is no row, because `strata packs` reads a registry. |
| `:packs NAME` | The versions of the pack `NAME`. |
| `:packs NAME VERSION` | Where the version runs. |
| `:packs NAME A B` | The diff of the versions `A` and `B`. |
| Enter on a pack line of the detail of a record | The versions of a pin of `strata behind RECORD`, in its registry. `j` and `k` select the line. |
| Enter on a pack line of the detail of a profile version | The versions of a pack of the version, in its registry. `j` and `k` select the line. A pack with no registry has no pack line. |
| Enter on a pack line of the detail of a cluster | The versions of a pack that the update that waits changes, in the registry of the update. `j` and `k` select the line. A pack with no registry has no pack line. |
| Enter on a row of `:registries` | The packs of that registry. |

## Compare two marked rows

Space marks two rows, and `d` opens their diff side by side, here the records of 1.1.0 and 1.1.1:

```text
{{#include ../output/tui-diff.txt}}
```

| Part of the diff | What it shows |
| --- | --- |
| A line with `│` | Side A on the left, and side B on the right. |
| `~` | The two sides of the line differ. On a terminal with colors, the line has a color too. |
| `layers with no change` | The packs with no change, as one line. |
| A pack that changed | Its status, its change flags, and its impact. Then its version, and each value and manifest that changed, on each side. |

`R` on a diff with a cluster side adds the answer of Palette, here for the record of 1.1.1 and `search`:

```text
{{#include ../output/tui-diff-repave.txt}}
```

`S` on two or more marked records shows whether they are one release:

```text
{{#include ../output/tui-same-release.txt}}
```

| How to open it | Command |
| --- | --- |
| Space on two rows, then `d`, or `:compare A B` | `strata compare A B` |
| `R` in the diff, or `:compare A B --repave` | `strata compare A B --repave`: see [Ask Palette if the change repaves](compare/repave.md). |
| Space on two or more records, then `S`, or `:same-release A B ...` | `strata same-release A B ...` |

| Rule | What it says |
| --- | --- |
| A row that Space marks | A row of `:records`, `:profiles`, or `:clusters`, or a version of a pack. `compare` reads one cluster, so `d` on a saved tag filter gives the error of `compare`. |
| Side A of `d` | When the table holds two marked rows, the upper row. For two versions of a pack, the older. Else the row that you marked first, such as a record and then a cluster. |
| `R` | It asks Palette only when `compare --repave` takes the two sides. One side is a cluster, such as `cluster:NAME` or a record of a cluster. Else the status line gives the error of `compare --repave`. |
| The records of `S` | The marked records of `:records`, in the order of the glob. |
| `j` and `k` in a diff | They move the lines, for a diff that is longer than the terminal. |

## The frame and the keys

| Part of the frame | What it shows |
| --- | --- |
| The header | The tenant, the project, the glob of the records, and what the reads show about the key. That is `each read works`, or the permission that Palette refused, with its error code. Or it is `a read failed:`, the name of the first read that failed, and its error. |
| The second line of the header | The roles of the key in the project, then in the tenant, such as `Project Viewer (project), Tenant Viewer (tenant)`. A line wider than the terminal ends with `…`. A refusal shows its error code, such as `HTTP 403 AccessDenied` for a key with no `user.get` in the tenant. See [The roles of the key](../internals/palette/clusters.md#the-roles-of-the-key). |
| The status line | The last message, or the keys. After `s`, `c`, or `o`, the command of strata that writes the same file, with the path last. |

| Key | What it does |
| --- | --- |
| `:` | Opens a screen, such as `:records`, `:registries`, `:packs NAME`, or `:compare A B`. |
| `/` | Keeps the rows that hold a text. |
| `Enter` | Opens the row. |
| `Esc` | Goes back, or clears the filter. |
| `Space` | Marks the row, or clears its mark. |
| `d` | Opens the diff of the two marked rows, side by side. |
| `s` | Writes the record of the row: see [The keys that write a file](#the-keys-that-write-a-file). |
| `c` | Writes the candidate file of the row. |
| `o` | Writes the report of the screen. |
| `a` | Asks Palette about a move to the newest version: see [The reads and the questions](#the-reads-and-the-questions). |
| `R` | Asks Palette whether the move of the cluster to a newer version replaces the nodes: see [The reads and the questions](#the-reads-and-the-questions). In a diff with a cluster side, it adds the answer of Palette to `--repave`. |
| `S` | Shows whether the marked records are one release. |
| `?` | Shows each key. |
| `r` | Reads the screen again from Palette. |
| `j, Down` | Goes to the next row, or to the next line of a diff. |
| `k, Up` | Goes to the row before, or to the line before. |
| `q, Ctrl-C` | Ends the UI. |

## The keys that write a file

`s`, `c`, and `o` write a local file, and the status line first shows the command of strata that writes the same file:

```text
{{#include ../output/tui-key-record.txt}}
```

| Key | Where | The command that writes the same file |
| --- | --- | --- |
| `s` | A profile version of `:profiles`, a cluster of `:clusters`, or a version of `:packs NAME` | `strata snapshot REF -o PATH`. The path is in the folder of the glob, so `:records` reads the record. |
| `c` | A record of `:records`, or a profile version of `:profiles` | `strata candidate REF -o PATH`. |
| `o` | A screen with one command: `:records`, `:profiles`, `:clusters`, `:registries`, `:packs NAME`, or where a version runs | `strata COMMAND --format FORMAT > PATH`. The extension of the path gives the format: `md` gives `markdown`, `json` gives `json`, and another gives `terminal`. |

| Key on the line of the path | What it does |
| --- | --- |
| A character, or `Backspace` | Edits the path. |
| `Enter` | Writes the file. A file that exists needs a second yes: `y`. |
| `Esc` | Writes nothing. |

Enter writes the record, as `strata snapshot` writes it:

```text
{{#include ../output/tui-key-written.txt}}
```

`strata verify` passes on that record:

```text
{{#include ../output/tui-key-verify.txt}}
```

A second `s` and Enter find the file, and ask before they write over it:

```text
{{#include ../output/tui-key-exists.txt}}
```

`o` on `:registries` writes the report of `strata list registries --format markdown`:

```text
{{#include ../output/tui-key-report.txt}}
```

## The reads and the questions

Enter reads only, and `a` on a pack line of the detail of a record asks Palette about the move to the newest version:

```text
{{#include ../output/tui-key-ask.txt}}
```

| Case | What the UI does |
| --- | --- |
| A read of Palette runs | It runs off the thread of the UI. The row or the title of the table shows `reading`, and the keys work while the read runs. |
| A move back and forth | The UI keeps each answer, so it reads Palette one time. `r` reads it again. |
| A read fails | The read gives no document, or the command of a document exits `2` on it: see [Each screen holds the documents of its commands](#each-screen-holds-the-documents-of-its-commands). An example is a record that strata cannot check, because the run has no key. The status line and the header name the read, with the error code of Palette, such as `HTTP 403: AccessDenied`. The screen stays. |
| A row with an error, in a read that works | The row shows the error code of Palette, as the output of its command does. An example is a cluster that `list` could not read. |
| A glob that matches no file | The glob holds no record. No screen reads the glob, so no read fails for it. The status line says `the glob holds no record`. The detail of a profile version or of a cluster gives the command that records it. |
| A glob that is no valid pattern | An example is `'bad[glob/*.json'`. Each read of the glob fails, as `strata verify` of that glob fails. The status line and the header name the read, with the error of `strata verify`. `--print :records` exits `2`, and standard error names the read. |
| A question to Palette | Only a key of the table below asks one, and the status line names the question. A view that names the question asks it too, such as `:compare A B --repave`. Enter, `r`, and `--print` of another view read only: each request is a `GET`, or the `POST` of a search. `--print` of another view asks a question only when `--keys` presses such a key. |
| The roles of the key | The UI reads them one time, before the first read of a screen. A refusal shows only in the header, and each screen still works. `--print` does not read them. |
| The UI ends, or panics | It gives the terminal back. |

| Key that asks Palette a question | Where | Command |
| --- | --- | --- |
| `a` | The detail of a profile version of `:profiles` | `strata behind GLOB`: the impact of each move to the newest version. Palette gets a question about the move of each pin that is behind: see [Palette accepts the move, or refuses it](behind.md#palette-accepts-the-move-or-refuses-it). |
| `a` | A pack line of the detail of a record, for a pack that is behind | `strata behind RECORD --pin LAYER/NAME`, which asks the validate route of the profile version. See [Palette accepts the move, or refuses it](behind.md#palette-accepts-the-move-or-refuses-it). |
| `R` | The detail of a cluster of `:clusters` | `strata compare RECORD cluster:NAME --repave`, for each record that moves the cluster to a newer version. The cluster keeps its nodes. For some packs, Palette can save the address of a console: see [Ask Palette if the change repaves](compare/repave.md). |
| `R` | A diff with a cluster side, or `:compare A B --repave` | `strata compare A B --repave`. The cluster keeps its nodes: see [Ask Palette if the change repaves](compare/repave.md). |

## Each screen holds the documents of its commands

`--print :records --json` writes each document of the screen and its rows, with the arguments that print the same document, apart from the times:

```text
{{#include ../output/tui-documents.txt}}
```

| Exit | Meaning |
| --- | --- |
| `0` | The UI ended with `q`. With `--print`, each read and each write worked: each command of the screen exits `0` or `1` on its document. |
| `2` | A read of `--print` failed: it gave no document, or the command of a document exits `2` on it. Standard error names each such read. Or a write of `--keys` failed. Or the UI has no terminal, and the command has no `--print`. |

| Document | When its command exits `2`, and the read fails |
| --- | --- |
| `verify` | Strata could not check a record. A `verify.whoError` does not change the exit. |
| `behind` | Strata could not check a pin or a profile version: `summary.errors` or `summary.profileErrors` is not `0`. |
| `same-release` | Strata could not read a project or a version of a label. |
| `list` | Strata could not read a kind, which `errors` names. A cluster or a profile version that it could not read does not change the exit. |
| `consumers` | Strata found no consumer, and a reading failed. A cluster that strata could not read counts in `clustersRead.unread`, with no error. |
| `consumers pack:REGISTRY/NAME@VERSION` | No profile version that pins the pack version has a consumer, and strata could not read one of them or its consumers. |
| `packs` and `compare` | Never: these commands exit `2` only with no document. |

## Options

The help of the command:

```text
{{#include ../output/help-tui.txt}}
```

| Option | What it does |
| --- | --- |
| `--records` | The glob of the record files, in quotes. |
| `--project`, `--project-name` | The project of each read, as for `strata verify`. An empty `--project` is tenant scope. |
| `--print` | It writes one screen to standard output with no UI, and exits. It takes the screen as `:` takes it, such as `':packs NAME'` or `':compare A B'`. The book, the tests, and the live example read a screen so. |
| `--json` | With `--print`, it writes the document of each command of the screen and of its rows, with the arguments of the command. |
| `--keys` | With `--print`, it presses each key of the text before the print, as a person types them. A line break is Enter. Standard error gets the status line, such as the command of a path, or the note of a write. The live example writes a record so. |
| `-h` (`--help`), `-V` (`--version`) | The help, and the version. |
