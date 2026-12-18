# Report formats

`--format terminal` is the default. `--format markdown` is for a pull request
comment or an issue. `--format json`, or `--json`, is for a script or a language
model.

[The look of each line](#the-look-of-each-line) gives the stream of each line.

## The terminal report

```text
{{#include ../output/tag-verify.txt}}
```

| Line | Content |
| --- | --- |
| first | The two sides and their uids. A cluster side reads `<name>@<version> on cluster <cluster>`, with the cluster uid. The update that waits for a cluster reads `<name>@<version> pending for cluster <cluster>`. An edge host side reads `<name>@<version> on edge host <host>`, and a cluster group side reads `<name>@<version> pinned by cluster group <group>`. A pack side is its pack ref, such as `'pack:Public Repo/kubernetes@1.35.3'`, with the pack uid. |
| `root` | The two roots, and `IDENTICAL`, `SAME CONTENT`, or `CHANGED`. |
| `note` | A cause of the result. [Notes in the report](./cases/compare.md#notes-in-the-report) lists the notes. |
| `palette` | Only with `--repave` or `--validate`: the answer of Palette for the cluster side, such as `no repave` or `accepts`. It is the answer of a check, at the place that [The look of each line](#the-look-of-each-line) gives. See [strata compare](../commands/compare/repave.md). |
| `images` | The number of images and charts that changed, and the number of packs that carry them. Below a changed pack, one line for each changed image or chart. |
| `consumers` | The number of clusters that used each side when strata read it. Only a profile version has consumers. When one side is a cluster, a candidate, or a pack, the line is a sentence about the profile side alone. Against a cluster, it tells you if that cluster is one of the consumers. Between two clusters, or two packs, there is no line. |
| `variables` | `unchanged`, or `CHANGED` with one line for each added or removed variable, and one line for each changed field. Between two packs there is no line. |
| `cluster values` | Only between two clusters with different variable values: one line for each value, as `<profile>.<variable>: "old" -> "new"`. A sensitive variable shows `(sensitive)`. |
| `cluster tiers` | Only between two cluster records: the state of each tier (`applied`, `policy`, `running`, `shape`, `labels`), and one line for each changed field. See [Two clusters on one release differ](../use-cases/cluster-tiers.md). |
| `<n> packs:` | The count of the packs, and the count of each status: `5 packs: 4 changed, 0 added, 0 removed, 1 unchanged`. The heading names the kind, so a row of a pack gives its layer and its name. |
| a pack | One line for each pack, in layer order: the layer, the name, the version, and the flags. Below a changed pack: the upstream digest, the changed values, the manifest changes, and the impact. `upstream unknown` says that the pack has no upstream digest. |
| `who:` | Only after `verify --who` on a record that drifted: the writes in the audit log since the record, one line each. |
| `DRIFT:`, `UNVERIFIED:`, or `OK:` | Only after `verify`: the verdict. [The look of each line](#the-look-of-each-line) gives its place. |

The variable traits are `required`, `sensitive`, `hidden`, and `immutable`. A
value in the `cluster values` block never changes `IDENTICAL`, because the
values of a cluster are not part of the release. A changed variable definition
does change it.

- Without `--full`, strata cuts a value longer than 120 characters, and gives
  its length. With `--full`, the report shows each value whole. The JSON
  document always keeps the full value.
- A changed value that reads a profile variable on side B, and not on side A,
  ends with `(from a variable)`. An example is
  `~ cluster.id: 0 -> "{{.spectro.var.cluster_id}}" (from a variable)`. The
  cluster gives the value of the variable, so the report cannot give it.
- When the version of a pack moves, the line of its values counts the values
  that came with the new version. See
  [The values that came with the new version](./impact.md#the-values-that-came-with-the-new-version).
- Strata cuts a root to its first twelve characters. It cuts the hash of an
  upstream digest the same way, and keeps the name of the algorithm:
  `sha256:ff3df77ebc9c`. The markdown comment cuts them the same way, and the
  JSON document keeps them full.
- Strata compares a value that is not valid YAML, such as an unquoted Go
  template, as trimmed text. The report says so.
- `--full` adds a unified diff of the raw values and of each changed manifest.
  See [See the full diff](../commands/compare/versions.md#see-the-full-diff).

### Colors

| Color | Used for |
| --- | --- |
| bold green | `IDENTICAL`, `SAME CONTENT`, `OK`, `ADDED`, and the same-content note |
| bold red | `CHANGED`, `DRIFT`, `REMOVED`, `repave`, and `may-repave` |
| bold yellow | `UNVERIFIED`, the other notes, and `variables CHANGED` |
| bold | a profile version, and the answer of a check |
| blue | `IDENTITY`, a renamed tag, and the ref of a cluster or an edge host |
| magenta | `UPSTREAM`, and the name of a registry |
| yellow | `AUTHORED`, `cluster-wide`, the `~` of a changed pack, the pack-order note, the cluster states `Provisioning`, `Pending`, `Importing`, and `unknown`, and a warning |
| dim yellow | `IMAGES` and `CHARTS`: details of `AUTHORED`, so `AUTHORED` reads as the flag |
| cyan | `in-place`, the `@@` line of a unified diff, and the ref of a pack |
| red | old values, the `-` of a removed line, the cluster states `Error`, `Deleting`, and `Deleted`, and an error |
| green | new values, the `+` of an added line, and the cluster state `Running` |
| dim | `sync`, `none`, unchanged packs, uids, roots, and the progress notes |

`strata list`, `strata consumers`, and `strata-preflight --verbose` color a
cluster state. A state that strata does not know has no color.

Strata decides the color in this order:

- `--color=never` or `--no-color` removes it.
- `--color=always`, or `--color` with no value, forces it.
- Then `NO_COLOR` removes it.
- Then `CLICOLOR_FORCE` forces it, also for a pipe and also when `TERM` is
  `dumb`.
- Then `TERM=dumb` removes it.
- Then a terminal gets it.

Standard output and standard error each get their own decision in this order.
The table of [The look of each line](#the-look-of-each-line) gives the stream
of each class of line. A command with no `--color`, such as `snapshot`, starts at `NO_COLOR`.

`strata-preflight` writes each class of line to the same stream, and uses the
same order for each stream. It takes `--color` with a value: `auto`, `always`,
or `never`.

The diffs of `--full` use the same colors.

### The look of each line

Each line that strata writes is of one class, and each class has one look. The
text of the line keeps the class with no color, so a pipe and a CI log show it
too.

| Class | Stream | Look on a terminal | With no color |
| --- | --- | --- | --- |
| A note of the progress | standard error | dim | It starts with `strata:`. |
| The report | standard output | plain | the same text |
| The answer of a check | standard output, or standard error for `snapshot --validate` | bold, and the last line | the same text, last |
| A warning | standard error | yellow | It starts with `strata: warning:`. |
| An error | standard error | red | It starts with `strata: error:`. |

`--json` does not change: the document has no color. For the error of `--json`,
see [Errors](./errors.md).

Here the notes come first, and the answer of Palette is the last line:

```text
{{#include ../output/candidate-validate-accepts.txt:1:5}}
```

The answer of each check is the last line of the check:

- `verify`: the verdict, `OK:`, `DRIFT:`, or `UNVERIFIED:`. The writes of
  `--who` and each `INVALID:` line come before it.
- `verify` of many records: the line of the counts.
- `same-release`: the verdict, `SAME RELEASE:` or `NOT THE SAME RELEASE:`.
- `compare --repave` and `compare --validate`: each `palette` line, after the
  report and the diffs of `--full`.
- `behind`: the answer of Palette about the bump of a pin, as the last line of
  the lines of that pin.
- `snapshot --validate`: the line `palette    accepts`, after the record and
  its notes. A refusal gives each `palette    refuses:` line, and then its
  error.
- `strata-preflight`: the verdict, `OK:`, `FAIL:`, `NOT READY:`, or
  `NOT COUNTED:`, after the scorecard.

An error stops a check, so the error is the last line then.

### The kind of each thing

The text names the kind of each thing that strata prints, also with no color. A
row gives the ref of its thing, so the output teaches the input. Or a heading
above the rows names their kind, such as `2 registries` or `5 packs:`. Then each
row stays short. A ref goes in single quotes when it holds a space or another
character that a shell reads. So a copy of the ref pastes back into a shell.

| Kind | Text | Color |
| --- | --- | --- |
| a profile version | `<name>@<version>` | bold |
| a pack | `pack:<registry>/<name>@<version>` | cyan |
| a cluster, an edge host | `cluster:<uid>`, `edgehost:<uid>` | blue |
| a registry | the word `registry` and its name, or a heading of registries | magenta |

The color is a second channel only. Where a sentence names a thing, a word of
its kind comes first, such as `cluster payments` or `registry Public Repo`. A
ref names its registry by its uid when the name of the registry holds a `/`, as
[Refs](./refs.md#rules) says.

| Command | What names the kind |
| --- | --- |
| `list --detail` | Each pack under a profile version is its ref, with `(tag <tag>)` when the profile pins another name. A pack with no registry reads `pack <name> <version> (no registry)`. |
| `packs` | The heading of each registry: `registry <registry>, pack <name>: <count>`. Each row below it is one version. |
| `behind` | Each row of a pin is the ref of the pin, and each row of a profile version is `<name>@<version>`. A carrier line gives the ref of the carried pack, with no registry: the newer version can take the pack from another registry. |
| `consumers` | Each row starts with the ref of the consumer: `cluster:<uid>` or `edgehost:<uid>`. A cluster template and an app deployment have no ref, so the row starts with the uid and ends with the kind. |
| `compare`, `verify` | A pack side of the heading is its ref. The heading `<n> packs:` comes before the rows of the packs. |
| `snapshot` of a set | Each line names the cluster by its ref, and then by its name. |

### A control character of a text of Palette

The terminal report, the notes, the warnings, and the line `strata: error:`
quote the texts of Palette. A name, a state, and the message of an error are
such texts. The markdown of `--format markdown` quotes them too, and a person
can read the markdown on a terminal.

Such a text can hold a control character. An ESC can start an escape sequence of the terminal, which changes the color or
moves the cursor. A carriage return moves the cursor to the start of the line,
so the next text covers the text before it. A line break in a text of one line
starts a new line, and that line can read as a line of strata.

A mark of the direction of a text, such as U+202E, is not a control character.
But a terminal that reads the mark can show the characters after it from right
to left. So a name can show as another name. The marks are the characters of
the property `Bidi_Control` of Unicode.

So strata writes each control character and each mark of direction of such a
text as a visible escape:

| Character | Escape |
| --- | --- |
| ESC | `\u{1b}` |
| carriage return | `\r` |
| line break | `\n` |
| tab | `\t` |
| a mark of direction | its number in hexadecimal, such as `\u{202e}` |
| each other control character | its number in hexadecimal, such as `\u{7f}` |

The width of a column counts each character of the escape, so the columns stay
in line. The colors of strata, and the line breaks between the lines of strata,
do not change. The diffs of `--full` and each fenced block of the markdown keep
the line break at the end of each line. They escape each other control
character.

The diff library of `--full` also ends a line at a carriage return with no line
break after it. So `--full` writes a line break after such a carriage return,
on the terminal and in the markdown. Each line of the diff shows on its own
line, with `\r` at its end. The field `unified` of the JSON keeps the text of
the diff library.

The two header lines of a diff of `--full` name the key of the pack and the
name of the manifest. Each header is one line, also in the field `unified` of
the JSON. So a header writes each control character and each mark of direction
of these names as its escape, such as `\n`. The field `key` of the JSON keeps
the name as Palette gave it.

A line and a cell of the markdown write a `\` before the `\` of an escape, as
before each `\` of a text. So GitHub shows the escape of the terminal. A code
span, a fenced block, and the `<summary>` of a fold show the escape as it is:
see [The markdown comment](#the-markdown-comment).

`strata-preflight` writes its terminal report, its markdown, and its lines of
`--verbose` in the same way. A watch writes the note of each reading in the same
way too. A browser reads a mark of direction as a terminal does. So the HTML
report of `strata-preflight` writes each mark of direction as its escape. It
writes each control character as it is.

Strata writes each `\` of a text as it is. So a text with the two characters
`\n` and a text with a line break show the same. A `\` of a value or of a
command keeps its form, such as the `\d` of a pattern. To tell the two texts
apart, use `--json`.

`--json`, the records, and the JSON object of an error keep each text as Palette
gave it. Only the header lines of the field `unified` have the escapes. JSON
writes a control character with an escape of its own, such as `\u001b`.

## The markdown comment

```text
{{#include ../output/compare-markdown.txt:1:2}}
```

{{#include ../output/compare-markdown.txt:3:}}

The comment has:

- a header table with the two uids, the two roots, the consumers of each side,
  and the fetch times
- a `Consumers:` line in place of that row, when only one side is a profile
  version: against a candidate, a cluster, or a pack
- a result line with the result, the maximum impact, the pack counts, and the
  state of the variables
- a `Note:` line for each note of the terminal report, and the order note as a
  quotation after the pack blocks. [Notes in the report](./cases/compare.md#notes-in-the-report)
  lists the notes
- one table row for each pack, with the layer, name, version, flags, and impact
- one collapsible `diff` block for the variables, and one for the cluster values
  when two clusters give different values
- one collapsible `diff` block for each changed pack, with the changed values,
  the upstream digest, and the manifest changes
- with `--full`, the unified diffs in `diff` code blocks

`verify` adds a `Verify` line and the verdict. The `Verify` line states the
status in the word of the verdict: `OK`, `UNVERIFIED`, or `DRIFT`.

The markdown writes each `&`, `<`, and `>` of a text as an entity, and GitHub
shows the same characters. A text from an answer, such as a message of Palette,
can hold a tag of HTML. A job summary or a pull request comment shows that tag
as text, also the tag of a link. A value in a code span, such as a uid,
shows as it is. [same-release](./cases/same-release.md#a-download-that-holds-no-archive)
shows the answer of the host of a chart in a reason. `strata-preflight` writes
its markdown in the same way.

The markdown also writes a `\` before each mark of markdown in a text: `*`,
`_`, `[`, `]`, `~`, a backtick, and a `\`. GitHub shows the same characters. So
a link, an emphasis, or a code span in a message of Palette shows as text. A
run of `_` with a letter or a digit on each side starts no emphasis. So such a
run stays as it is, as in `aws_stack`.

GitHub reads a `@name` in a text as a mention, and a mention notifies the
person or the team. So the markdown writes the entity of a zero width space
after each `@` that can start a mention: `@&#8203;name`. GitHub shows the same
text, and the mention notifies nobody. A `@` after a letter or a digit of ASCII
starts no mention, as in an address of mail or in `kubernetes@1.30.1`. Such a
`@` stays as it is. A value in a code span shows no mention, so it stays as it
is too.

GitHub reads a `#12` or an `owner/repo#12` in a text as a link to an issue. A
link to an issue of another repository also adds an event to that issue. So the
markdown writes the entity of a zero width space after each `#` that has a
digit after it: `#&#8203;12`. GitHub also reads `GH-12` as a link, in each case
of the letters, so a `GH-` with a digit after it gets the same entity. A `GH-`
after a letter or a digit of ASCII stays as it is, as in `high-12`.

GitHub shows the same text, and the text links to no issue. A value in a code
span shows no link to an issue, so it stays as it is.

The `<summary>` of the fold of a pack is a block of HTML, and GitHub reads no
markdown in it. But GitHub reads a mention and a link to an issue there too. So
the words of the `<summary>` get each entity and each zero width space of a
text, and no `\` before a mark. A blank line ends the block, so each line end
in the words is its escape.

GitHub makes a link of a bare address from its text as it is. So an escape in
the address shows in the link, and the link goes to another target. The
markdown keeps an address that GitHub surely links as it is, with each `&`,
mark, and `@` in it. GitHub reads no mention in a link. Each other part of the
text keeps its escapes. The markdown keeps an address that has each of these
forms:

- It starts with `https://` or `http://`, after a space, a `(`, a `"`, or a
  `'`, or at the start of the text.
- Or it starts with `www.` after a space or a `(`.
- Its host has two labels or more, as in `docs.example.com`. A label holds
  letters, digits, and `-` of ASCII, with a letter or a digit at each end.
- It holds only printable characters of ASCII, and no `<`.
- It does not end with an entity, such as `&amp;`.

GitHub ends the link before the marks at the end of an address, such as the
`.` or the `)` of a sentence. A `\` before such a mark stays in the link. So the
markdown writes a `*` there as `&ast;`, and a `_` as `&lowbar;`. A `~` there
stays as it is. Each other address, such as `https://localhost/`, keeps its
escapes, and GitHub shows them in its link.

An address ends at a space, and before the escape of a control character or of
a mark of direction. GitHub ends a link only at a space or a `<`. So the
markdown writes the tag `<wbr>` between the address and the escape, and GitHub
shows no character for it. A text `see https://example.com/a`, a line break,
and `next` give `` see https://example.com/a<wbr>\\nnext ``. The link holds only
the address, and the text after it shows `\nnext`.

An address can also start right after an escape. GitHub links a scheme only
when no letter comes before it. So after `\n`, `\r`, or `\t`, the markdown
keeps the escapes of the address, and GitHub makes no link. After an escape
such as `\u{1b}`, the address keeps its form. GitHub makes no link of a `www.`
right after an escape.

A `|` ends a cell of a table. So a cell writes each `|` of a text as `\|`, also
in an address. The table reads `\|` as `|` before it makes the link, so the link
keeps its target. A line, such as a heading or the `Note:` line, keeps each `|`
as it is. Outside a table, GitHub keeps the `\` of `\|` in the link of an
address, and the link goes to another target.

A line end in a text starts a new line of markdown, and it ends the row of a
table. Markdown reads a carriage return with no line break after it as a line
end too. So the markdown writes each line break of a text as `\n`, and each
carriage return as `\r`, in a line and in a cell. Each other control character
and each mark of direction gets its escape too: see
[A control character of a text of Palette](#a-control-character-of-a-text-of-palette).

Each fenced block has a fence of three backticks. When its text holds a run of
three or more backticks, the fence is longer than each run. So a line of the
values of a pack cannot end the block of `--full`, and the text after that line
stays in the block.

## The JSON document

The JSON is never colored and never cut. `--compact` writes it on one line.
With `--full`, a changed pack also has the unified diffs in the field `unified`:
see [The field unified](./documents.md#the-field-unified).
[JSON documents](./documents.md) describes each document.

## The one-line reports

`verify` with many files or with `--summary`, `same-release`, `consumers`,
`behind`, `list`, and `packs` print one line for each item. `verify`,
`same-release`, and `behind` close with a summary line. `consumers`, `list`,
and `packs` head each group with a count. `snapshot` of a `tag:` or `filter:`
set prints one `wrote` or `removed` line for each file. Each command page shows
the lines: [verify](../commands/verify.md),
[same-release](../commands/same-release.md),
[consumers](../commands/consumers.md), [behind](../commands/behind.md),
[list](../commands/list.md), [packs](../commands/packs.md), and
[snapshot](../commands/snapshot.md). `--format markdown` writes the same lines
as a table.
