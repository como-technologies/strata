# Write the documentation

The book is the documentation. `README.md` is the entry point, not a second copy.

```bash
just docs-serve        # build the book and open it at http://localhost:3000
just docs              # build the book, and fail when mdbook prints a warning
just docs-examples     # run each command of the book again, and write docs/src/output/
just docs-check        # fail when docs/src/output/ is not current
just docs-lint         # test each link with mdbook-lint
just api-docs          # build the rustdoc of the public items into target/doc/ and print the path of the HTML
```

`mdbook` warns on a search index larger than 10,000,000 bytes, so the search does not include
`development/live-runs.md` and `development/live-example.md`, which grow at each live window.

The book needs `mdbook`, `mdbook-mermaid`, and `mdbook-gruvbox`. `just
docs-lint` needs `mdbook-lint`:

```bash
cargo install mdbook mdbook-mermaid mdbook-gruvbox mdbook-lint
```

## Rules

1. **Keep the README short.** It says what strata does, gives a quick start and
   the requirements, and links to the book. A deep dive goes in the book. Add at
   most one link line to the README for it.
2. **Write ASD-STE100 Simplified Technical English.** This applies to the book,
   the README, the help text of the commands, the code comments, and the commit
   messages. See [The style rules](#the-style-rules).
3. **Include the output. Do not copy it.** Each output of strata in the book is
   a file in `docs/src/output/`, which `just docs-examples` writes. Never paste
   an output of strata into a page.
4. **Do not show internal names to a user.** The root is a digest. Only
   [The hashes and the root](../internals/hashes.md) names the tree behind it.
5. **Put each fact in one place.** Link to it from other pages.
6. **State a live result as a fact** in
   [What Palette does](../internals/palette.md), and add the check that
   establishes it to
   [What the live example verifies](./live-runs.md). Neither page tells the
   reader which day a run happened on. `just docs-check` fails on a page that
   cites a run id.
7. **Read the code of Palette first.** Do it before you state what Palette does,
   or write a check that depends on it. [The code of
   Palette](./changes.md#the-code-of-palette) says where to find the latest
   code. In a page, a code comment, or a commit message, cite no path, line
   number, or function name from the code of Spectro Cloud. That code
   changes, and the reference becomes wrong. Give the error code that Palette
   returns, or link the live run that shows the behavior.

## Where a page goes

| Content | Section |
| --- | --- |
| Install, configure, the first commands | Getting started |
| What a command does, its output, what to expect, its options | Commands: one page for each command |
| A problem, the commands that find it, and the fix | Use cases: one page for each problem |
| Scripts, CI, and the library | Automation |
| Tables and field lists | Reference |
| How strata calculates, and what Palette does | How it works |
| How to build, test, release, and write | Development |

## A command page

A command page ends with the `--help` of its command, from
`docs/src/output/help-<command>.txt`, so its options are those of the binary.
Its text also names each option of that help, with what the option does or a
link to the page that says. `just docs-check` fails on a command page that
omits the help, or that has no sentence for an option.

A long command page splits by what the command reads. The command page keeps
what the command does, a table of its pages, what to expect, and its options.
A table names each option and links the page that shows it. One page
in `docs/src/commands/<command>/` holds each kind of subject or question, with
its output and its options, and `SUMMARY.md` lists it under the command. A
page in that directory is not a command page: `just docs-check` reads the help
of the command page alone. `snapshot`, `compare`, and `preflight` are split.

## A page of the first three parts

A new reader reads the introduction, Getting started, and Commands first. So a
page of these three parts keeps to these rules:

| Part of the page | The rule |
| --- | --- |
| The start | It says what the page gives the reader, in three sentences or fewer. |
| An example | One sentence before it says what to look at. Then the command and its output come. |
| The text between two outputs | No paragraph: only a heading, a table, a diagram, or the one sentence of the next example. |
| An edge case | It goes to a page of [More cases](../reference/cases/index.md), or to another page of a later part. The page keeps a link to it. |
| A flow, a set of steps, or parts that connect | A `mermaid` diagram shows it. |
| A list of rules | A table holds it. |

`each_page_of_the_first_three_parts_starts_short_and_gives_one_sentence_before_each_example`
of `tests/docs.rs` tests the start, the examples, and the text between two outputs. It reads the
pages from `SUMMARY.md`, up to the heading `# Use cases`. A callout of the playground is not in
the start.

## Serve a chapter, to try a command by hand

```bash
just playground          # the tenant of the chapter "list"
just playground compare  # another chapter
```

The runner builds the tenant of that chapter, serves it, prints the settings to
export, and waits. It runs no step and writes no output file, so a page can be
tried by hand before its output is generated. It is also how a reader follows
the book without a tenant.

A chapter that changes its own tenant calls `serve_here` at that point. The
playground then serves the tenant that the steps before the change describe. The steps after it read the change in the page, because the
playground does not make it. Put `serve_here` before an `edit`, a second publish
under one name, or any other line that a step of the page is written to cause.

A chapter that calls `open` at its end opens that command on the terminal in
place of the wait, with the settings of the chapter. `just playground tui` opens
`strata tui` so. The playground stops when the command ends. A step that writes
a file that the command reads, such as a record, is a `prepare`. The playground
runs it too, and the book does not show it.

The playground takes each chapter that `r.chapter(...)` starts in
`xtask/src/chapters/`. No second list of the chapters exists, so a new chapter
needs no other change. Two chapters with one name stop the runner.

`just playground CHAPTER-N` serves state `N` of the chapter. A chapter has one
state more than its calls of `serve_here`. `just docs-check` fails on a page
that gives `just playground` with a chapter that the runner does not start. It
also fails on a state that the chapter does not have.

## A playground demo has one look

Each place that sends a reader to the playground uses one callout, so the reader
sees a demo as a demo on each page:

```markdown
<div class="playground-demo">

`just playground loop-1` serves this tenant on this machine, with no key and no cost.

</div>
```

`docs/playground.css` styles the box and writes its label, "Playground demo". So do
not write the label on a page. Do not name the class `playground`: mdBook reserves it,
and it puts a run button in each element of that class. `just docs-check` fails on a `just playground`
outside a callout, and on a callout that does not name the recipe. It skips the
pages of `development/`, which describe the recipe to a maintainer.

## Add an output

`xtask` runs each command against a local stand-in for the Palette API, which is
`xtask/src/palette.rs`. The stand-in serves JSON files, one for each
request. It answers an export or a download request that accepts JSON with `{"Reader":{}}`,
as Palette does. Each chapter of the runner builds the tenant that one page needs, from
the real pack data in `examples/`. It changes the tenant between commands as
Palette does.

In a role binding of the system, the stand-in gives only the subject that is the
user of the key, as Palette does. `key-users.json` at the root of the tenant
names the user of each key, and `Tenant::key_users` writes it. The key of a
chapter is `EXAMPLE_KEY` of `xtask/src/book.rs`. `Tenant::user` writes the answers of
the user of the key and of its roles, at tenant scope.

A pack version that a chapter adds, such as a pre-release, gets a uid and a
digest of its own in its registry. An upgrade of a pin takes the uid and the
digest of the new version from the listing of the registry of the pin. A version
that the listing does not hold gets a uid and a digest of its own in that
registry. See
[The pack-ref digest](../internals/palette/packs.md#the-pack-ref-digest) and
[A pack that moves between registries](../internals/palette/packs.md#a-pack-that-moves-between-registries).

Each edit changes the pin and its pack summary in `packs/manifests` together, at
a publish, at an edit in place, and in a draft. As in Palette, the summary takes
the uid, the registry, and the digest of the pinned version. It takes the name
and the values of the pin. The answer has the metadata of the profile, so a new
name of the profile also changes the answer. In a draft, the profile takes the
new name and the new version at once, as a `PUT` does. The stand-in refuses a
draft with the name and the version of another profile, as Palette does: see
[Drafts](../internals/palette/profiles.md#drafts).

A test of `xtask/src/tenant/edit.rs` applies one edit of each variant of `Edit`.
Its build fails on a new variant until the test holds an edit of it.

`xtask/src/chapters/ids.rs` holds the uid of each object that a chapter builds,
as a const. Give a new object a const with a uid of its own. A test of `xtask`
reads each const of the file. It fails when two consts have the same uid, and
names the two consts.

1. Find the chapter of the page in `xtask/src/chapters/`. To add one, put
   `r.chapter("name", env)` in the file of its group of pages.
2. Build the tenant with `projects`, `profile`, `profile_own_copy`, `addons`,
   `cluster`, and `registries`. Change it with `edit`, `on_cluster_reclaim`,
   and `set_value`.
3. Add a step with its name, the expected exit code, whether to keep standard
   error, and the command:

   ```rust
   r.step("verify-drift", 1, false, "strata verify releases/1.1.1/dev.json");
   r.step("snapshot-profile", 0, true, "strata snapshot aws-stack@1.1.1 -o r.json");
   ```

   Two steps with one name go into one file. `r.excerpt(name, from, pattern)`
   writes the lines of an output that a page teaches.
4. Run `just docs-examples`, and include the file:

   ````markdown
   ```text
   \{{#include ../output/verify-drift.txt}}
   ```
   ````

   `\{{#include ../output/file.txt:1:20}}` includes lines 1 to 20.

A step with another exit code stops the runner. The runner replaces each time
stamp with `2026-09-17T09:30:00Z`, and the home folder of the run with `~`. So a
file changes only when strata changes.
The time that a step takes changes with the load of the machine. So no output
shows a duration: the runner writes `1 ms` for each count of milliseconds, and
`after 0s` for each count of seconds. When a new output prints a duration in a
new form, add the form to `Clock` in `xtask/src/book.rs`.

A change to Palette behavior in the stand-in needs a live run that shows it. It also needs a
fact in [the list of the facts of Palette](./facts.md), with the route of the stand-in and the
live check.

A field that a fact reads and no page shows goes in the chapter `fields`. See
[The fields of the stand-in](./facts.md#the-fields-of-the-stand-in).

## The questions for a record

[Questions for a record](../reference/record-questions.md) gives one `jq` line
for each question, with its output. The chapter `record-questions` in
`xtask/src/chapters/reference.rs` writes the records of the page, and a step of
the chapter runs each line.

The test
`each_jq_line_of_the_questions_for_a_record_gives_the_output_that_the_page_includes`
of that file runs the chapter again. Then it runs the `jq` line of each question
on its record, and compares the output with the file that the page includes. A
field that a record no longer holds gives `null` or no line, and the test fails
on each. The test needs the examples and the binaries, so `just docs-check` runs
it, and `just test` does not.

## The style rules

Test each sentence: does it tell an expert something that the command, the
heading, and their own knowledge do not? If not, delete it.

- Write short sentences: 20 words or fewer in a procedure, 25 in a description.
- Put six sentences or fewer in a paragraph, and three words or fewer in a noun
  cluster.
- Use the active voice and the present tense.
- Write one instruction in each sentence. Start a condition with "if" or "when".
- Use "can" and "must". Do not use "may", "might", "should", or "would". Use
  "could" only as the past tense of "can".
- Use "make sure", not "verify" or "ensure", in prose. A command name is a
  technical name, so `strata verify` is correct.
- Do not use a phrasal verb such as "set up", "look up", or "carry out".
- Do not use a verb form in "-ing" where a noun or a clause can do the work.
- Do not use a contraction, an idiom, or a figure of speech.
- Use American spelling.
- Put a placeholder such as `<name>` in a code span. In other text, mdBook reads
  it as an HTML tag that nothing closes, and `just docs` fails on the warning.
- Put a short fact in a comment on the command line, not in a sentence above it.
- Start a warning with the instruction. Put it in a block quote with bold text.

## The check of the comment sentences

```bash
just comment-words           # the comments that the change adds, against origin/main
just comment-words v0.33.0   # the comments that the change adds after another base
```

The recipe reads the diff of the work tree against the merge base of the base
and `HEAD`. It counts the words of each comment sentence that holds an added
line. It reads the line comments, `//` and `#`, and the block comments,
`/* ... */`, of the code, the CodeQL queries, the scripts, and the configuration
files. It names the file and the line of each sentence of more than 25 words,
and then exits 1.

The recipe counts a word and a sentence as the tests of the book do. A sentence
that the change does not touch is not in the count. A line of a file that git
finds as moved is not an added line. A change of a tracked file is in the diff,
also when git does not stage it. A file that git does not track is not in the
diff. The theme files of [The theme](#the-theme) are not in the count.

The recipe reads a file with a space or a character that is not ASCII in its
name. A file that the recipe reads and whose name is not UTF-8 stops it with
exit 2, as it stops `just copies`. The message names the file. The recipe skips
another such name, such as the name of an image.

A comment after code on its line is not in the count. A `//`, a `#`, or a `/*`
after code can also be in a string, and the recipe reads no string of a
language. Read each such comment of the change against
[The style rules](#the-style-rules).

The job `lint and test` of CI runs `just comment-words HEAD^1`, so each change
keeps the rule. On a pull request, the first parent of the commit is the base
branch. On a push to `main`, it is the commit before. On a merge group, it is the
commit before the pull request in the queue.

## The theme

`docs/gruvbox/` and `docs/mermaid*.js` are generated and tracked. `just
docs-theme` installs them again.

`docs/theme/favicon.svg` is the favicon of the book. It is a copy of the light
mark in `assets/logo/`, and a test of the observer makes sure that it stays
the same. The book keeps its gruvbox theme.
